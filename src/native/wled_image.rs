use crate::model::Result;
use gif::{ColorOutput, DecodeOptions, DisposalMethod, MemoryLimit};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    num::NonZeroU64,
    sync::{Arc, Mutex, OnceLock},
};

const MAX_SOURCE_PIXELS: usize = 4096;
const MAX_CLIP_PIXELS: usize = 512 * 1024;
const MAX_FILE_BYTES: usize = 1024 * 1024;

struct Frame {
    rgb: Vec<u32>,
    delay_ms: u64,
}

pub(crate) struct Clip {
    width: usize,
    height: usize,
    frames: Vec<Frame>,
}

type Cache = BTreeMap<[u8; 32], Arc<Clip>>;

pub(crate) fn clip(bytes: &[u8]) -> Result<Arc<Clip>> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    if bytes.len() > MAX_FILE_BYTES {
        return Err("WLED Image GIF exceeds 1 MiB".into());
    }
    let digest: [u8; 32] = Sha256::digest(bytes).into();
    let cache = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
    if let Some(cached) = cache
        .lock()
        .map_err(|_| "WLED GIF cache unavailable")?
        .get(&digest)
    {
        return Ok(cached.clone());
    }
    let decoded = Arc::new(decode(bytes)?);
    let mut cache = cache.lock().map_err(|_| "WLED GIF cache unavailable")?;
    if cache.len() >= 4 {
        cache.pop_first();
    }
    cache.insert(digest, decoded.clone());
    Ok(decoded)
}

fn decode(bytes: &[u8]) -> Result<Clip> {
    let mut options = DecodeOptions::new();
    options.set_color_output(ColorOutput::RGBA);
    options.set_memory_limit(MemoryLimit::Bytes(
        NonZeroU64::new((4 * MAX_SOURCE_PIXELS) as u64).unwrap(),
    ));
    options.check_frame_consistency(true);
    let mut reader = options
        .read_info(bytes)
        .map_err(|error| format!("WLED GIF: {error}"))?;
    let width = usize::from(reader.width());
    let height = usize::from(reader.height());
    let count = width * height;
    if !(1..=MAX_SOURCE_PIXELS).contains(&count) {
        return Err("WLED GIF must contain 1–4096 source pixels".into());
    }
    let mut clip = Clip {
        width,
        height,
        frames: Vec::new(),
    };
    let mut screen = vec![0; count];
    while let Some(frame) = reader
        .read_next_frame()
        .map_err(|error| format!("WLED GIF: {error}"))?
    {
        if clip.frames.len() >= 512 || (clip.frames.len() + 1) * count > MAX_CLIP_PIXELS {
            return Err("WLED GIF exceeds the decoded frame budget".into());
        }
        let fw = usize::from(frame.width);
        let fh = usize::from(frame.height);
        let x = usize::from(frame.left);
        let y = usize::from(frame.top);
        if x + fw > width || y + fh > height || frame.buffer.len() != 4 * fw * fh {
            return Err("Invalid WLED GIF frame rectangle".into());
        }
        let previous = (frame.dispose == DisposalMethod::Previous).then(|| screen.clone());
        for row in 0..fh {
            for col in 0..fw {
                let index = 4 * (row * fw + col);
                let rgba = &frame.buffer[index..index + 4];
                if rgba[3] != 0 {
                    screen[(y + row) * width + x + col] =
                        u32::from_be_bytes([rgba[0], rgba[1], rgba[2], 255]);
                }
            }
        }
        clip.frames.push(Frame {
            rgb: screen.clone(),
            delay_ms: 10 * u64::from(frame.delay),
        });
        if let Some(previous) = previous {
            screen = previous;
        } else if frame.dispose == DisposalMethod::Background {
            for row in 0..fh {
                let start = (y + row) * width + x;
                screen[start..start + fw].fill(0);
            }
        }
    }
    if clip.frames.is_empty() {
        return Err("WLED GIF has no frames".into());
    }
    Ok(clip)
}

impl Clip {
    pub(crate) fn raster(
        &self,
        state: &mut super::timed::State,
        now: f64,
        speed: f64,
    ) -> crate::pixel_extension::Raster<'_> {
        let rate = 2_f64.powf(4. * (speed.clamp(0., 1.) - 0.5));
        let duration = |frame: &Frame| frame.delay_ms.max(20);
        let period = self.frames.iter().map(duration).sum::<u64>();
        let mut at =
            ((super::wled::phase(state, now, rate) * 1000. + 1e-7).floor() as u64) % period;
        let frame = self
            .frames
            .iter()
            .find(|frame| {
                let delay = duration(frame);
                if at < delay {
                    true
                } else {
                    at -= delay;
                    false
                }
            })
            .expect("nonempty decoded GIF with positive frame durations");
        crate::pixel_extension::Raster {
            width: self.width,
            height: self.height,
            rgba8: &frame.rgb,
        }
    }
}

pub(crate) fn evaluate(
    props: &BTreeMap<String, Value>,
    count: usize,
    state: &mut super::timed::State,
    context: &super::wled::Context<'_>,
) -> Result<Vec<[f64; 4]>> {
    use super::{num, text, wled_segments::dimensions};

    let name = text(props, "Image", "");
    if name.is_empty() {
        return Ok(vec![[0.; 4]; count]);
    }
    let bytes = context
        .resources
        .get(name)
        .ok_or_else(|| format!("WLED Image cannot find project resource {name}"))?;
    let (width, height) = dimensions(count, num(props, "Columns", 0.) as usize)?;
    let clip = clip(bytes)?;
    let frame = clip.raster(state, context.time, num(props, "Speed", 0.5));
    let rgba = |packed: u32| {
        packed
            .to_be_bytes()
            .map(|channel| f64::from(channel) / 255.)
    };
    let colors: Vec<_> = (0..count)
        .map(|i| {
            let sample = if height == 1 {
                i * frame.rgba8.len() / count
            } else {
                let x = (i % width) * clip.width / width;
                let y = (i / width) * clip.height / height;
                y * clip.width + x
            };
            rgba(frame.rgba8[sample])
        })
        .collect();
    let blur = num(props, "Blur", 0.).clamp(0., 1.);
    if blur == 0. {
        return Ok(colors);
    }
    Ok((0..count)
        .map(|index| {
            let x = index % width;
            let y = index / width;
            let neighbors = [
                (x > 0).then(|| index - 1),
                (x + 1 < width).then(|| index + 1),
                (y > 0).then(|| index - width),
                (y + 1 < height).then(|| index + width),
            ];
            let mut sum = colors[index];
            let mut weight = 1.;
            for neighbor in neighbors.into_iter().flatten() {
                let color = colors[neighbor];
                for (total, component) in sum.iter_mut().zip(color) {
                    *total += blur * component;
                }
                weight += blur;
            }
            sum.map(|component| component / weight)
        })
        .collect())
}
