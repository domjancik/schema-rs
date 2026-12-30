use super::*;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    pub(super) fn enableTimelineAudio();
    fn chooseTimelineAudio(id: &str);
    fn audioReady() -> String;
    fn audioBytes() -> Vec<u8>;
    fn audioAsset(id: &str, bytes: &[u8]);
    fn clearTimelineAssets();
    fn syncTimelineAudio(json: &str) -> String;
}

#[derive(Default)]
pub(super) struct Player {
    pub(super) status: String,
    pub(super) audition: bool,
    source: Option<(String, u64, String, Option<String>)>,
    loaded: Option<(String, std::path::PathBuf)>,
    active: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pending: Option<std::sync::mpsc::Receiver<Result<Option<Import>, String>>>,
    #[cfg(not(target_arch = "wasm32"))]
    assets: Arc<schema_audio::Assets>,
    #[cfg(not(target_arch = "wasm32"))]
    device: Option<schema_audio::Device>,
}
struct Import {
    name: String,
    bytes: Vec<u8>,
    duration: f64,
    #[cfg(not(target_arch = "wasm32"))]
    file: Option<std::path::PathBuf>,
}
#[cfg(not(target_arch = "wasm32"))]
fn read_audio(path: std::path::PathBuf) -> Result<Import, String> {
    let duration = schema_audio::Media::File(path.clone()).duration()?;
    let name = path
        .file_name()
        .ok_or("Choose an audio file")?
        .to_string_lossy()
        .into_owned();
    let len = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
    if len > 8 * 1024 * 1024 {
        return Ok(Import {
            name,
            duration,
            bytes: vec![],
            file: Some(path),
        });
    }
    Ok(Import {
        name,
        duration,
        bytes: std::fs::read(path).map_err(|e| e.to_string())?,
        file: None,
    })
}
impl Studio {
    pub(crate) fn invalidate_audio(&mut self) {
        self.sequence.media.loaded = None;
    }
    pub(super) fn choose_audio(
        &mut self,
        key: String,
        relink: Option<String>,
    ) -> Result<(), String> {
        if self.node.signed_in() {
            return Err("Import or relink on the show host".into());
        }
        let asset = match &relink {
            Some(i) => i.clone(),
            None => id()?,
        };
        self.sequence.media.source = Some((key, self.serial, asset.clone(), relink));
        #[cfg(target_arch = "wasm32")]
        chooseTimelineAudio(&asset);
        #[cfg(target_os = "windows")]
        {
            let (tx, rx) = std::sync::mpsc::channel();
            self.sequence.media.pending = Some(rx);
            std::thread::spawn(move || {
                let file = crate::stage::dialog(
                    "Audio\0*.wav;*.mp3;*.ogg;*.flac\0All files\0*.*\0\0",
                    "Import timeline audio\0",
                );
                let _ = tx.send(file.and_then(|p| p.map(read_audio).transpose()));
            });
        }
        #[cfg(not(any(target_os = "windows", target_arch = "wasm32")))]
        self.begin("seq:file", "Local audio path", String::new());
        Ok(())
    }
    #[cfg(not(any(target_os = "windows", target_arch = "wasm32")))]
    pub(super) fn import_path(&mut self, path: &str) -> Result<(), String> {
        self.finish_audio(read_audio(path.into())?)
    }
    fn finish_audio(&mut self, import: Import) -> Result<(), String> {
        let (key, serial, asset, relink) = self
            .sequence
            .media
            .source
            .take()
            .ok_or("No pending import")?;
        if self.serial != serial || self.node.signed_in() {
            return Err("Project changed during import".into());
        }
        let mut lib = self.library_data()?;
        let mut next = self.doc.clone();
        let mut resource = String::new();
        if !import.bytes.is_empty() {
            resource = format!("audio/{asset}");
            let mut bundle = next.engine_bundle()?;
            bundle.resources.insert(resource.clone(), import.bytes);
            schema_rs::bundle::validate_resources(&bundle.resources)?;
            bundle.project = seed();
            next.extras = Some(serde_json::to_string(&bundle).map_err(|e| e.to_string())?);
        }
        lib.assets.insert(
            asset.clone(),
            tl::Asset {
                name: import.name,
                duration: import.duration,
                resource,
            },
        );
        let clip_id = id()?;
        if relink.is_none() {
            let t = lib.timelines.get_mut(&key).ok_or("Timeline removed")?;
            let start = now(t, self.position_of(&key), self.sequence.beats);
            t.clips.push(clip(
                clip_id.clone(),
                Source::Audio(asset.clone()),
                start,
                import.duration,
            ));
            t.duration = t.duration.max(start + import.duration);
        }
        next.source = Some(Arc::new(tl::store(next.source.as_deref(), lib)?));
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = import.file {
            use std::io;
            let root = &self.projects.path;
            if root.as_os_str().is_empty() {
                return Err("Save the project before attaching long audio".into());
            }
            let destination = root.join(tl::media_path(&asset)?);
            let mut from = std::fs::File::open(path).map_err(|e| e.to_string())?;
            std::fs::create_dir_all(destination.parent().unwrap()).map_err(|e| e.to_string())?;
            if !destination
                .parent()
                .unwrap()
                .canonicalize()
                .map_err(|e| e.to_string())?
                .starts_with(root.canonicalize().map_err(|e| e.to_string())?)
            {
                return Err("Invalid project media folder".into());
            }
            let mut to = std::fs::File::create_new(&destination)
                .map_err(|e| format!("Cannot replace existing media · {e}"))?;
            if let Err(e) = io::copy(&mut from, &mut to) {
                drop(to);
                let _ = std::fs::remove_file(destination);
                return Err(e.to_string());
            }
        }
        self.commit(next, "Timeline audio")?;
        self.sequence.media.loaded = None;
        if relink.is_none() {
            self.sequence.clip = Some(clip_id);
            self.sequence.lane = None;
        }
        Ok(())
    }
    pub(crate) fn poll_media(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        let result = self
            .sequence
            .media
            .pending
            .as_ref()
            .and_then(|rx| rx.try_recv().ok());
        #[cfg(target_arch = "wasm32")]
        let result = {
            let raw = audioReady();
            if raw.is_empty() {
                None
            } else {
                let meta: Value = serde_json::from_str(&raw).unwrap_or_default();
                Some(if let Some(e) = meta["error"].as_str() {
                    Err(e.to_owned())
                } else if let Some(duration) = meta["duration"].as_f64() {
                    Ok(Some(Import {
                        name: meta["name"].as_str().unwrap_or("Audio").into(),
                        duration,
                        bytes: audioBytes(),
                    }))
                } else {
                    Ok(None)
                })
            }
        };
        if let Some(result) = result {
            #[cfg(not(target_arch = "wasm32"))]
            {
                self.sequence.media.pending = None;
            }
            match result.and_then(|file| file.map(|f| self.finish_audio(f)).transpose()) {
                Err(e) => {
                    self.say(&e);
                    self.sequence.media.status = e;
                }
                Ok(_) => self.sequence.media.status.clear(),
            }
        }
        let remote = self.node.signed_in();
        if !remote {
            self.sequence.media.audition = false;
        }
        let audio = if remote {
            &self.node.timeline.audio
        } else {
            &self.rig.timeline.audio
        };
        let playback =
            audio.playing && !audio.voices.is_empty() && (!remote || self.sequence.media.audition);
        if !playback && !self.sequence.media.active {
            return;
        }
        let frame = if playback {
            audio.clone()
        } else {
            tl::AudioFrame::default()
        };
        let identity = (self.projects.id.clone(), self.projects.path.clone());
        if playback && self.sequence.media.loaded.as_ref() != Some(&identity) {
            match self.load_audio_assets() {
                Ok(()) => self.sequence.media.loaded = Some(identity),
                Err(err) => {
                    let _ = self.sequence.media.sync(&tl::AudioFrame::default());
                    self.sequence.media.status = err;
                    return;
                }
            }
        }
        self.sequence.media.active = playback;
        self.sequence.media.status = self.sequence.media.sync(&frame).err().unwrap_or_default();
    }
    fn load_audio_assets(&mut self) -> Result<(), String> {
        let lib = self.library_data()?;
        let mut b = self.doc.engine_bundle()?;
        #[cfg(not(target_arch = "wasm32"))]
        let mut assets = schema_audio::Assets::new();
        #[cfg(target_arch = "wasm32")]
        clearTimelineAssets();
        for (id, asset) in lib.assets {
            if asset.resource.is_empty() {
                #[cfg(not(target_arch = "wasm32"))]
                if !self.projects.path.as_os_str().is_empty() {
                    let p = self.projects.path.join(tl::media_path(&id)?);
                    if let (Ok(root), Ok(path)) =
                        (self.projects.path.canonicalize(), p.canonicalize())
                        && path.starts_with(root)
                    {
                        assets.insert(id, schema_audio::Media::File(path));
                    }
                }
            } else if let Some(bytes) = b.resources.remove(&asset.resource) {
                #[cfg(not(target_arch = "wasm32"))]
                assets.insert(id, schema_audio::Media::Bytes(bytes.into()));
                #[cfg(target_arch = "wasm32")]
                audioAsset(&id, &bytes);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.sequence.media.assets = Arc::new(assets);
        }
        Ok(())
    }
}
impl tl::AudioPlayer for Player {
    fn sync(&mut self, f: &tl::AudioFrame) -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let frame = schema_audio::Frame {
                epoch: f.epoch,
                playing: f.playing,
                voices: f
                    .voices
                    .iter()
                    .map(|v| schema_audio::Voice {
                        path: v.path.clone(),
                        asset: v.asset.clone(),
                        offset: v.offset,
                        gain: v.gain,
                        rate: v.rate,
                    })
                    .collect(),
            };
            if self.device.is_none() {
                self.device = Some(schema_audio::Device::start()?)
            }
            self.device
                .as_ref()
                .unwrap()
                .submit(frame, self.assets.clone())
        }
        #[cfg(target_arch = "wasm32")]
        {
            let status = syncTimelineAudio(&serde_json::to_string(f).map_err(|e| e.to_string())?);
            if status.is_empty() {
                Ok(())
            } else {
                Err(status)
            }
        }
    }
}
use tl::AudioPlayer;
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn timeline_media_roundtrip() {
    let mut s = Studio::new();
    s.sequence_action("new").unwrap();
    let key = s.sequence.selected.clone();
    s.sequence.media.source = Some((key.clone(), s.serial, "silent".into(), None));
    let mut wav = b"RIFF".to_vec();
    wav.extend(16036u32.to_le_bytes());
    wav.extend(
        b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x80\x3e\0\0",
    );
    wav.resize(16044, 0);
    s.finish_audio(Import {
        name: "Silence".into(),
        bytes: wav.clone(),
        duration: 1.,
        file: None,
    })
    .unwrap();
    let b = s.doc.engine_bundle().unwrap();
    assert_eq!(b.resources["audio/silent"], wav);
    let mut engine = EngineSession::new(b.project.clone()).unwrap();
    engine.import_bundle(b, Some(0)).unwrap();
    engine.timeline_control(Control::Select(key)).unwrap();
    engine.timeline_control(Control::Play).unwrap();
    engine.advance(0.25).unwrap();
    let mut silent = tl::NullPlayer::default();
    engine.sync_audio(&mut silent).unwrap();
    assert_eq!(silent.0.voices[0].asset, "silent");
    s.history_step(false);
    assert!(s.doc.engine_bundle().unwrap().resources.is_empty());
    s.history_step(true);
    assert_eq!(
        s.doc.engine_bundle().unwrap().resources["audio/silent"],
        wav
    );
}
