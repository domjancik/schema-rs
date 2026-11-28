//! Host protocol for independently installed pixel effect runners.

use crate::model::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, time::Duration};

pub const MAX_MESSAGE_BYTES: usize = 64 * 1024;
const MAX_STATE_BYTES: usize = 24 * 1024;
pub(crate) const KEY: &str = "Plugin.Pixel";
const FRAME_TIME_BUDGET: Duration = Duration::from_millis(6);
const CALL_TIME_BUDGET: Duration = Duration::from_millis(3);
const FRAME_CALL_BUDGET: usize = 64;

#[derive(Serialize)]
pub struct Frame<'a> {
    pub protocol: u32,
    pub operation: &'a str,
    pub width: usize,
    pub height: usize,
    pub time: f64,
    pub delta: f64,
    pub seed: u32,
    pub parameters: &'a BTreeMap<String, Value>,
    pub audio: Option<AudioFrame<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raster: Option<Raster<'a>>,
    pub input_colors: &'a [[f64; 4]],
    pub state: Option<&'a Value>,
}

#[derive(Serialize)]
pub struct Raster<'a> {
    pub width: usize,
    pub height: usize,
    pub rgba8: &'a [u32],
}

#[derive(Serialize)]
pub struct AudioFrame<'a> {
    pub level: f64,
    pub peak: f64,
    pub power: f64,
    pub pitch: f64,
    pub beats: &'a [bool],
    pub bands: &'a [f64],
}

impl<'a> From<&'a crate::inputs::Audio> for AudioFrame<'a> {
    fn from(input: &'a crate::inputs::Audio) -> Self {
        Self {
            level: input.level,
            peak: input.peak,
            power: input.power,
            pitch: input.pitch,
            beats: &input.beats,
            bands: &input.bands,
        }
    }
}

pub struct Reply {
    pub colors: Vec<[f64; 4]>,
    pub state: Option<Value>,
}

pub trait Runtime: Send + Sync {
    fn draw(&self, provider: &str, frame: &Frame<'_>, deadline: Duration) -> Result<Reply>;
}

pub fn encode(frame: &Frame<'_>) -> Result<Vec<u8>> {
    let bytes = serde_json::to_vec(frame).map_err(|_| "Cannot encode pixel extension frame")?;
    if bytes.len() > MAX_MESSAGE_BYTES {
        return Err("Pixel extension frame exceeds request budget".into());
    }
    Ok(bytes)
}

pub fn decode(bytes: &[u8]) -> Result<Reply> {
    if bytes.len() > MAX_MESSAGE_BYTES {
        return Err("Pixel extension reply exceeds message budget".into());
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, untagged)]
    enum WireReply {
        Packed {
            rgba8: Vec<u32>,
            state: Option<Value>,
        },
        Normalized {
            colors: Vec<[f64; 4]>,
            state: Option<Value>,
        },
    }
    let reply: WireReply =
        serde_json::from_slice(bytes).map_err(|_| "Invalid pixel extension reply")?;
    Ok(match reply {
        WireReply::Packed { rgba8, state } => Reply {
            colors: rgba8
                .into_iter()
                .map(|color| color.to_be_bytes().map(|channel| f64::from(channel) / 255.))
                .collect(),
            state,
        },
        WireReply::Normalized { colors, state } => Reply { colors, state },
    })
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct State {
    pub operation: String,
    pub width: usize,
    pub height: usize,
    pub value: Value,
}

impl State {
    pub(crate) fn validate(&self) -> Result<()> {
        if self.operation.is_empty()
            || self.operation.len() > 80
            || !self
                .width
                .checked_mul(self.height)
                .is_some_and(|count| (1..=512).contains(&count))
            || !serde_json::to_vec(&self.value).is_ok_and(|bytes| bytes.len() <= MAX_STATE_BYTES)
        {
            return Err("Invalid pixel extension state".into());
        }
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct Budget {
    time: Duration,
    calls: usize,
}

impl Budget {
    pub(crate) fn draw(
        &mut self,
        runtime: &dyn Runtime,
        provider: &str,
        frame: &Frame<'_>,
    ) -> Result<(Vec<[f64; 4]>, Option<State>)> {
        let remaining = FRAME_TIME_BUDGET.saturating_sub(self.time);
        if remaining.is_zero() || self.calls == FRAME_CALL_BUDGET {
            return Err("Pixel extension frame budget exhausted".into());
        }
        self.calls += 1;
        let started = crate::clock::Instant::now();
        let reply = runtime.draw(provider, frame, remaining.min(CALL_TIME_BUDGET));
        self.time += started.elapsed();
        let reply = reply?;
        if reply.colors.len() != frame.width * frame.height
            || reply
                .colors
                .iter()
                .flatten()
                .any(|color| !(0. ..=1.).contains(color))
        {
            return Err("Invalid pixel extension color bank".into());
        }
        let state = reply.state.map(|value| State {
            operation: frame.operation.to_owned(),
            width: frame.width,
            height: frame.height,
            value,
        });
        if let Some(state) = &state {
            state.validate()?;
        }
        Ok((reply.colors, state))
    }
}

#[cfg(feature = "native")]
pub mod native;
