use rodio::{Decoder, OutputStreamBuilder, Sink, Source, mixer::Mixer};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{BufReader, Cursor, Read, Seek},
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

#[derive(Clone)]
pub enum Media {
    Bytes(Arc<[u8]>),
    File(PathBuf),
}

trait Reader: Read + Seek + Send + Sync {}
impl<T: Read + Seek + Send + Sync> Reader for T {}

impl Media {
    fn decode(&self) -> Result<Decoder<Box<dyn Reader>>, String> {
        let (reader, len): (Box<dyn Reader>, u64) = match self {
            Self::Bytes(bytes) => (Box::new(Cursor::new(bytes.clone())), bytes.len() as u64),
            Self::File(path) => {
                let f = File::open(path).map_err(|e| e.to_string())?;
                let len = f.metadata().map_err(|e| e.to_string())?.len();
                (Box::new(BufReader::new(f)), len)
            }
        };
        Decoder::builder()
            .with_data(reader)
            .with_byte_len(len)
            .with_seekable(true)
            .build()
            .map_err(|e| e.to_string())
    }
    pub fn duration(&self) -> Result<f64, String> {
        self.decode()?
            .total_duration()
            .filter(|d| !d.is_zero())
            .map(|d| d.as_secs_f64())
            .ok_or("Unknown audio duration".into())
    }
}

#[derive(Clone, Debug)]
pub struct Voice {
    pub path: Vec<String>,
    pub asset: String,
    pub offset: f64,
    pub gain: f64,
    pub rate: f64,
}
#[derive(Default, Clone)]
pub struct Frame {
    pub epoch: u64,
    pub playing: bool,
    pub voices: Vec<Voice>,
}
pub type Assets = BTreeMap<String, Media>;

struct Track {
    asset: String,
    base: f64,
    rate: f64,
    sink: Sink,
}
#[derive(Default)]
pub struct Player {
    epoch: u64,
    live: BTreeMap<Vec<String>, Track>,
}
impl Player {
    // A missing media file silences only that voice. A seek or loop must
    // invalidate every voice even when its path and asset are unchanged.
    pub fn sync(&mut self, output: &Mixer, frame: &Frame, assets: &Assets) -> Result<(), String> {
        if !frame.playing || frame.epoch != self.epoch {
            self.live.clear();
        }
        self.epoch = frame.epoch;
        if !frame.playing {
            return Ok(());
        }
        self.live
            .retain(|path, _| frame.voices.iter().any(|v| v.path == *path));
        let mut errors = Vec::new();
        for v in &frame.voices {
            if let Err(e) = self.follow(output, v, assets) {
                self.live.remove(&v.path);
                errors.push(format!("{}: {e}", v.asset));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join(" · "))
        }
    }
    fn follow(&mut self, output: &Mixer, v: &Voice, assets: &Assets) -> Result<(), String> {
        let pos = Duration::try_from_secs_f64(v.offset).map_err(|_| "Invalid offset")?;
        if !(0.001..=64.).contains(&v.rate) || !(0.0..=16.).contains(&v.gain) {
            return Err("Unsupported rate or gain".into());
        }
        let media = assets.get(&v.asset).ok_or("Relink missing media")?;
        if let Some(track) = self.live.get(&v.path) {
            let drift = (v.offset - track.base) / v.rate - track.sink.get_pos().as_secs_f64();
            if track.asset == v.asset
                && track.rate == v.rate
                && drift.abs() < 0.080
                && !track.sink.empty()
            {
                track.sink.set_volume(v.gain as f32);
                return Ok(());
            }
        }
        self.live.remove(&v.path);
        let mut decoder = media.decode()?;
        if !pos.is_zero() {
            decoder.try_seek(pos).map_err(|e| e.to_string())?;
        }
        let sink = Sink::connect_new(output);
        sink.set_volume(v.gain as f32);
        sink.set_speed(v.rate as f32);
        sink.append(decoder);
        self.live.insert(
            v.path.clone(),
            Track {
                asset: v.asset.clone(),
                rate: v.rate,
                base: v.offset,
                sink,
            },
        );
        Ok(())
    }
}

// Keep device startup, file opens and decoder seeks off the show clock.
// Bounded wakeups and a single mailbox avoid playing a backlog of old frames.
pub struct Device {
    tx: mpsc::SyncSender<()>,
    state: Arc<Mutex<(Frame, Arc<Assets>, Option<String>)>>,
}
impl Device {
    pub fn start() -> Result<Self, String> {
        let (tx, rx) = mpsc::sync_channel(1);
        let this = Self {
            tx,
            state: Default::default(),
        };
        let shared = this.state.clone();
        std::thread::Builder::new()
            .name("schema-audio".into())
            .spawn(move || {
                let mut stream = None;
                let mut player = Player::default();
                let mut previous = Arc::new(Assets::new());
                loop {
                    match rx.recv_timeout(Duration::from_secs(1)) {
                        Ok(()) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            player = Player::default();
                            continue;
                        }
                    }
                    let (frame, assets) = {
                        let s = shared.lock().unwrap();
                        (s.0.clone(), s.1.clone())
                    };
                    if !Arc::ptr_eq(&assets, &previous) {
                        player = Player::default();
                        previous = assets.clone();
                    }
                    if !frame.playing || frame.voices.is_empty() {
                        player = Player::default();
                        shared.lock().unwrap().2 = None;
                        continue;
                    }
                    if stream.is_none() {
                        match OutputStreamBuilder::open_default_stream() {
                            Ok(s) => stream = Some(s),
                            Err(e) => {
                                shared.lock().unwrap().2 = Some(e.to_string());
                                // Do not hammer device discovery on every clock tick.
                                std::thread::sleep(Duration::from_millis(1000));
                                continue;
                            }
                        }
                        // Preserve the pending wakeup if startup raced a seek or stop.
                        let s = shared.lock().unwrap();
                        if !s.0.playing || s.0.epoch != frame.epoch {
                            continue;
                        }
                    }
                    let err = player
                        .sync(stream.as_ref().unwrap().mixer(), &frame, &assets)
                        .err();
                    shared.lock().unwrap().2 = err;
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(this)
    }
    pub fn submit(&self, frame: Frame, assets: Arc<Assets>) -> Result<(), String> {
        let error = {
            let mut s = self.state.lock().unwrap();
            s.0 = frame;
            s.1 = assets;
            s.2.clone()
        };
        if let Err(mpsc::TrySendError::Disconnected(_)) = self.tx.try_send(()) {
            return Err("Audio worker stopped".into());
        }
        error.map_or(Ok(()), Err)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn impulse() -> Media {
        let mut wav = b"RIFF".to_vec();
        wav.extend(16036u32.to_le_bytes());
        wav.extend(
            b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x80\x3e\0\0",
        );
        wav.resize(16044, 0);
        wav[45] = 64;
        Media::Bytes(wav.into())
    }
    #[test]
    fn voices_are_independent_and_pause_clears_both() {
        let media = impulse();
        assert_eq!(media.duration().unwrap(), 1.0);
        let assets = Assets::from([("one".into(), media)]);
        let v = |p: &str, asset: &str| Voice {
            path: vec![p.into(), "clip".into()],
            asset: asset.into(),
            rate: 1.,
            offset: 0.,
            gain: 0.5,
        };
        let mut f = Frame {
            epoch: 1,
            playing: true,
            voices: vec![v("a", "one"), v("b", "one"), v("c", "missing")],
        };
        let (mix, mut output) = rodio::mixer::mixer(1, 8000);
        let mut player = Player::default();
        assert!(
            player
                .sync(&mix, &f, &assets)
                .unwrap_err()
                .contains("missing")
        );
        assert_eq!(player.live.len(), 2);
        let peak = output.by_ref().take(256).fold(0f32, f32::max);
        assert!((peak - 0.5).abs() < 0.01, "peak {peak}");
        f.voices.truncate(1);
        f.voices[0].offset = 0.25;
        f.epoch += 1;
        player.sync(&mix, &f, &assets).unwrap();
        assert_eq!(player.live.len(), 1);
        assert_eq!(player.live.values().next().unwrap().base, 0.25);
        f.playing = false;
        player.sync(&mix, &f, &assets).unwrap();
        assert!(player.live.is_empty());
        assert!(Media::Bytes(Arc::from([0u8; 64])).duration().is_err());
    }
}
