//! Packet order and physical edges only. No MIDI discovery, output or scene clock.
use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug)]
pub struct MidiPacket {
    pub generation: u64,
    pub sequence: u64,
    pub origin: Origin,
    pub bytes: [u8; 3],
}

#[derive(Debug)]
pub struct Movement {
    generation: u64,
    pub source: Source,
    pub sequence: u64,
    pub gesture: Gesture,
}

/// One decoder per logical connection. The host stamps the generation at ingress.
pub struct MidiInput {
    profile: Profile,
    generation: u64,
    connected: bool,
    last: u64,
    active: BTreeSet<String>,
}

impl MidiInput {
    pub fn mpd218() -> Self {
        Self::new(Profile::mpd218()).expect("bundled profile")
    }
    pub fn new(profile: Profile) -> Result<Self> {
        profile.validate()?;
        Ok(Self {
            profile,
            generation: 1,
            connected: true,
            last: 0,
            active: BTreeSet::new(),
        })
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    fn accept(&mut self, generation: u64, sequence: u64) -> bool {
        if !self.connected || generation != self.generation || sequence <= self.last {
            return false;
        }
        self.last = sequence;
        true
    }
    fn decode(&mut self, p: MidiPacket) -> Option<Sample> {
        let sample = self.profile.decode(p.bytes, p.origin)?;
        self.accept(p.generation, p.sequence).then_some(sample)
    }
    /// Consume the learn packet instead of playing it. Finish outstanding gestures before arming.
    pub fn learn(&mut self, p: MidiPacket) -> Option<Source> {
        if !self.active.is_empty() {
            return None;
        }
        let sample = self.decode(p)?;
        (p.bytes[0] & 0xf0 == 0xb0 || sample.value > 0.).then_some(sample.source)
    }
    pub fn feed(&mut self, p: MidiPacket) -> Option<Movement> {
        let Sample { source, value } = self.decode(p)?;
        let gesture = if p.bytes[0] & 0xf0 != 0xb0 && value == 0. {
            if !self.active.remove(&source.control) {
                return None;
            }
            Gesture::End
        } else if self.active.insert(source.control.clone()) {
            Gesture::Start { value }
        } else if p.bytes[0] & 0xf0 == 0xb0 {
            Gesture::Update { value }
        } else {
            return None;
        };
        Some(Movement {
            generation: self.generation,
            source,
            sequence: p.sequence,
            gesture,
        })
    }
    /// CC has no release. Call after flushing the last sample, using the same sequence stream.
    pub fn finish(&mut self, generation: u64, sequence: u64, control: &str) -> Option<Movement> {
        if !self
            .profile
            .controls
            .iter()
            .any(|c| c.id == control && matches!(c.message, Message::Absolute(_)))
            || !self.accept(generation, sequence)
            || !self.active.remove(control)
        {
            return None;
        }
        Some(Movement {
            generation: self.generation,
            source: Source {
                device: self.profile.id.clone(),
                control: control.into(),
            },
            sequence,
            gesture: Gesture::End,
        })
    }
    /// For a banked device call this alongside P5 Change::Loss.
    pub fn lost(&mut self) {
        self.connected = false;
        self.active.clear();
    }
    pub fn disconnect(&mut self, host: &mut EngineSession, runtime: &mut Runtime) -> Result<()> {
        self.lost();
        runtime.disconnect(host, &self.profile.id)
    }
    /// Replace a fixed decoder without letting queued packets cross the switch.
    /// A banked host must also send Change::Loss to its bank device first.
    pub fn switch_profile(
        &mut self,
        host: &mut EngineSession,
        runtime: &mut Runtime,
        profile: Profile,
    ) -> Result<u64> {
        profile.validate()?;
        self.disconnect(host, runtime)?;
        let generation = self.reconnect()?;
        self.profile = profile;
        Ok(generation)
    }
    pub fn reconnect(&mut self) -> Result<u64> {
        if self.connected {
            return Err("Disconnect the previous device first".into());
        }
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or("Connection generation exhausted")?;
        self.last = 0;
        self.connected = true;
        Ok(self.generation)
    }
}

impl MidiInput {
    /// Trusted local fixed inputs only. Banked movements must pass through Device::dispatch.
    pub fn fixed(
        &mut self,
        host: &mut EngineSession,
        runtime: &mut Runtime,
        m: Movement,
        expected: u64,
    ) -> Result<Option<Effect>> {
        if !self.connected || m.generation != self.generation || m.sequence != self.last {
            return Ok(None);
        }
        if !matches!(m.gesture, Gesture::Start { .. }) {
            let Some(id) = runtime.active_id(&m.source) else {
                return Ok(None);
            };
            return runtime.gesture(host, &id, m.gesture, expected).map(Some);
        }
        let p = host.engine.project();
        if crate::performance::banks::Plans::read(p)?
            .is_some_and(|plan| plan.devices.contains_key(&m.source.device))
        {
            return Err("Route this control through its active bank".into());
        }
        let list = assignments(p)?;
        let mut matches = by_source(&list, &m.source);
        let Some(b) = matches.next() else {
            return Ok(None);
        };
        if matches.next().is_some() {
            return Err("Ambiguous fixed control, select a binding".into());
        }
        runtime.gesture(host, &b.id, m.gesture, expected).map(Some)
    }
}
