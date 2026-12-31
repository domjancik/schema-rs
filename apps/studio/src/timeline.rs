//! Authoring stays in the ordinary project history. Only the show worker advances time.
use crate::*;
use schema_rs::{
    parameters,
    timeline::{self as tl, Clip, Control, Ease, Key, Lane, Library, Source, Tempo, Timeline},
};
mod media;
mod panel;
mod proposal;
#[cfg(test)]
mod tests;
#[cfg(debug_assertions)]
mod trial;

#[derive(Default)]
pub(crate) struct Editor {
    draft_key: usize,
    selected: String,
    beats: bool,
    lane: Option<String>,
    clip: Option<String>,
    media: media::Player,
}
fn pair(s: &str) -> (&str, &str) {
    s.split_once(':').unwrap_or((s, ""))
}
fn id() -> Result<String, String> {
    crate::storage::new_id()
}
fn modulation_recipe(name: &str) -> Result<Node, String> {
    let mut root = schema_rs::recipes::instantiate(name)?;
    // Recipe oscillators are free-running by default. The timeline owns their phase.
    if root.behavior == "Create.Value.LFO" {
        root.properties.insert("Clock mode".into(), json!(0));
    }
    Ok(root)
}
fn now(t: &Timeline, seconds: f64, beats: bool) -> f64 {
    let v = if beats {
        t.seconds_at((t.beat_at(seconds) * 4.).round() / 4.)
    } else {
        seconds
    };
    v.clamp(0., t.duration)
}
fn put(l: &mut Lane, at: f64, value: Value, linear: bool) {
    if let Some(k) = l.keys.iter_mut().find(|k| (k.at - at).abs() <= 1e-6) {
        k.value = value;
        return;
    }
    l.keys.push(Key {
        at,
        value,
        linear,
        ease: None,
    });
    l.keys.sort_by(|a, b| a.at.total_cmp(&b.at));
}
const TRANSITIONS: [(&str, bool, Option<Ease>); 5] = [
    ("Hold", false, None),
    ("Linear", true, None),
    ("Ease in", true, Some(Ease::In)),
    ("Ease out", true, Some(Ease::Out)),
    ("Smooth", true, Some(Ease::Smooth)),
];
fn segment(l: &Lane, at: f64) -> Option<usize> {
    let right = l.keys.partition_point(|k| k.at <= at + 1e-6);
    (right > 0 && right < l.keys.len()).then(|| right - 1)
}
fn clip(id: String, source: Source, start: f64, duration: f64) -> Clip {
    Clip {
        id,
        source,
        start,
        duration,
        offset: 0.,
        rate: 1.,
        looped: false,
        gain: 1.,
        muted: false,
    }
}
impl Editor {
    fn active<'a>(&self, lib: &'a Library) -> Option<(&'a String, &'a Timeline)> {
        lib.timelines
            .get_key_value(&self.selected)
            .or_else(|| lib.timelines.first_key_value())
    }
    fn pick(&mut self, key: &str) {
        self.selected = key.into();
        self.lane = None;
        self.clip = None
    }
    fn selected_lane<'a>(&self, t: &'a Timeline) -> Option<&'a Lane> {
        t.lanes.iter().find(|l| Some(&l.id) == self.lane.as_ref())
    }
    fn selected_clip<'a>(&self, t: &'a Timeline) -> Option<&'a Clip> {
        t.clips.iter().find(|l| Some(&l.id) == self.clip.as_ref())
    }
}
impl Studio {
    fn library_data(&self) -> Result<Library, String> {
        tl::load(self.doc.source.as_deref())
    }
    fn save_sequence(&mut self, lib: Library) -> Result<(), String> {
        let author = tl::store(self.doc.source.as_deref(), lib)?;
        self.edit("Timeline", |d| {
            d.source = Some(Arc::new(author));
            Ok(())
        })
    }
    fn automation_targets(&self) -> Vec<parameters::Descriptor> {
        parameters::catalogue(&self.doc.project)
            .into_iter()
            .filter(|d| parameters::remote_writable(&self.doc.project, d))
            .collect()
    }
    fn play_control(&mut self, key: &str, cmd: Control) -> Result<(), String> {
        let snapshot = self.playhead();
        let mut queue = vec![];
        if snapshot.selected.as_deref() != Some(key) {
            queue.push(Control::Select(key.into()))
        }
        queue.push(cmd);
        if self.node.signed_in() {
            if self.preview {
                return Ok(());
            }
            return self.node.timeline_send(queue);
        }
        self.send_performance(
            queue
                .into_iter()
                .map(|c| json!({"action":"timeline","control":c}))
                .collect(),
        );
        Ok(())
    }
    fn playhead(&self) -> &tl::Snapshot {
        if self.node.signed_in() {
            &self.node.timeline
        } else {
            &self.rig.timeline
        }
    }
    fn position_of(&self, key: &str) -> f64 {
        let s = self.playhead();
        if s.selected.as_deref() == Some(key) {
            s.audio.seconds
        } else {
            0.
        }
    }
    pub(crate) fn sequence_range(&self, k: &str) -> [f64; 2] {
        if k.starts_with("review:") {
            return self.review_field(k).map_or([0., 1.], |(_, range)| range);
        }
        let Ok(lib) = self.library_data() else {
            return [0., 1.];
        };
        let Some((_, t)) = self.sequence.active(&lib) else {
            return [0., 1.];
        };
        match k {
            "bpm" => [1., 400.],
            "gain" => [0., 4.],
            "rate" => [0.01, 16.],
            "duration" | "length" => [0.01, 3600.],
            "value" | "manual" => {
                if let Some(l) = self.sequence.selected_lane(t)
                    && let Some(d) = self
                        .automation_targets()
                        .iter()
                        .find(|d| d.reference == l.target)
                {
                    [d.min, d.max]
                } else {
                    [0., 1.]
                }
            }
            "beat" => [0., t.beat_at(t.duration)],
            _ => [0., t.duration],
        }
    }
    pub(crate) fn sequence_read(&self, k: &str) -> Value {
        if k.starts_with("review:") {
            return self.review_field(k).map_or(Value::Null, |(v, _)| v);
        }
        let Ok(lib) = self.library_data() else {
            return Value::Null;
        };
        let Some((id, t)) = self.sequence.active(&lib) else {
            return Value::Null;
        };
        let pos = self.position_of(id);
        let at = now(t, pos, self.sequence.beats);
        match k {
            "file" => json!(""),
            "name" => json!(t.name),
            "duration" => json!(t.duration),
            "seek" => json!(pos),
            "beat" => json!(t.beat_at(pos)),
            "bpm" => json!(
                t.tempo
                    .iter()
                    .rev()
                    .find(|p| p.at <= at)
                    .map_or(120., |p| p.bpm)
            ),
            "value" | "manual" | "stack" | "period" => {
                let Some(l) = self.sequence.selected_lane(t) else {
                    return Value::Null;
                };
                if k == "period" {
                    return l
                        .stack
                        .as_ref()
                        .and_then(|s| s.root.properties.get("Period"))
                        .cloned()
                        .unwrap_or_default();
                }
                if k == "stack" {
                    return json!(l.stack);
                }
                if k == "manual"
                    && let Some((_, v)) =
                        self.playhead().values.iter().find(|(r, _)| r == &l.target)
                {
                    return v.clone();
                }
                l.sample(at)
                    .or_else(|| {
                        self.automation_targets()
                            .into_iter()
                            .find(|d| d.reference == l.target)?
                            .typed_value
                    })
                    .unwrap_or_default()
            }
            "length" => self
                .sequence
                .selected_clip(t)
                .map(|c| json!(c.duration))
                .unwrap_or_default(),
            _ => self
                .sequence
                .selected_clip(t)
                .map(|c| json!(c)[k].clone())
                .unwrap_or_default(),
        }
    }
    pub(crate) fn sequence_write(&mut self, k: &str, v: Value) -> Result<(), String> {
        if k.starts_with("review:") {
            return self.review_key(k, Some(v));
        }
        if self.stagehand_busy() {
            return Err("Finish Stagehand review before editing the original timeline.".into());
        }
        #[cfg(not(any(target_os = "windows", target_arch = "wasm32")))]
        if k == "file" {
            return self.import_path(v.as_str().ok_or("Enter a file path")?);
        }
        let mut lib = self.library_data()?;
        let key = self
            .sequence
            .active(&lib)
            .ok_or("Create a timeline")?
            .0
            .clone();
        let t = lib.timelines.get_mut(&key).unwrap();
        let number = || v.as_f64().ok_or("Enter a number");
        let at = now(t, self.position_of(&key), self.sequence.beats);
        match k {
            "seek" | "beat" => {
                let pos = if k == "beat" {
                    t.seconds_at(number()?)
                } else {
                    number()?
                };
                return self.play_control(&key, Control::Seek(now(t, pos, self.sequence.beats)));
            }
            "name" => {
                t.name = v
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or("Enter a name")?
                    .to_owned()
            }
            "duration" => t.duration = number()?,
            "bpm" => {
                t.tempo.retain(|p| (p.at - at).abs() > 1e-6);
                t.tempo.push(Tempo { at, bpm: number()? });
                t.tempo.sort_by(|a, b| a.at.total_cmp(&b.at))
            }
            "value" | "manual" | "stack" | "period" => {
                let l = t
                    .lanes
                    .iter_mut()
                    .find(|l| Some(&l.id) == self.sequence.lane.as_ref())
                    .ok_or("Choose a parameter")?;
                if k == "stack" {
                    l.stack = serde_json::from_value(v).map_err(|e| e.to_string())?
                } else if k == "period" {
                    let period = number()?;
                    if period <= 0. {
                        return Err("Period must be positive".into());
                    }
                    let stack = l.stack.as_mut().ok_or("No oscillator")?;
                    stack.root.properties.insert("Period".into(), json!(period));
                } else {
                    let d = self
                        .automation_targets()
                        .into_iter()
                        .find(|d| d.reference == l.target)
                        .ok_or("Missing parameter")?;
                    let value = if d.kind == "integer" || d.kind == "enum" {
                        json!(number()?.round() as i64)
                    } else {
                        v
                    };
                    if k == "manual" {
                        return self.play_control(&key, Control::Override(l.target.clone(), value));
                    }
                    put(l, at, value, d.kind == "float")
                }
            }
            _ => {
                let c = t
                    .clips
                    .iter_mut()
                    .find(|c| Some(&c.id) == self.sequence.clip.as_ref())
                    .ok_or("Select a clip")?;
                match k {
                    "start" => c.start = number()?,
                    "length" => c.duration = number()?,
                    "offset" => c.offset = number()?,
                    "gain" => c.gain = number()?,
                    "rate" => c.rate = number()?,
                    _ => return Err("Unknown clip field".into()),
                }
            }
        }
        self.save_sequence(lib)
    }
    pub(crate) fn sequence_action(&mut self, k: &str) -> Result<(), String> {
        if k.starts_with("review:") {
            return self.review_key(k, None);
        }
        if self.stagehand_busy() {
            return Err("Finish Stagehand review before using the timeline transport.".into());
        }
        let (op, arg) = pair(k);
        let mut lib = self.library_data()?;
        if op == "new" {
            let i = id()?;
            lib.timelines.insert(
                i.clone(),
                Timeline {
                    name: format!("Timeline {}", lib.timelines.len() + 1),
                    duration: 30.,
                    tempo: vec![Tempo { at: 0., bpm: 120. }],
                    lanes: vec![],
                    clips: vec![],
                },
            );
            self.save_sequence(lib)?;
            self.sequence.pick(&i);
            return Ok(());
        }
        let key = self
            .sequence
            .active(&lib)
            .ok_or("Create a timeline")?
            .0
            .clone();
        let pos = self.position_of(&key);
        let t = lib.timelines.get_mut(&key).unwrap();
        let at = now(t, pos, self.sequence.beats);
        match op {
            "list" | "nest" => {
                let mut rows = lib
                    .timelines
                    .iter()
                    .filter(|(k, _)| op == "list" || **k != key)
                    .map(|(i, t)| {
                        (
                            format!("seq:{}:{i}", if op == "nest" { "link" } else { "pick" }),
                            t.name.clone(),
                        )
                    })
                    .collect::<Vec<_>>();
                if rows.is_empty() {
                    return Err("Create a second timeline to nest here".into());
                }
                if op == "list" {
                    rows.push(("seq:new".into(), "New timeline".into()))
                }
                self.menu(rows)
            }
            "pick" => self.sequence.pick(arg),
            "grid" => self.sequence.beats = !self.sequence.beats,
            "play" | "pause" | "stop" | "loop" => {
                #[cfg(target_arch = "wasm32")]
                if op == "play" {
                    media::enableTimelineAudio()
                }
                return self.play_control(
                    &key,
                    match op {
                        "play" => Control::Play,
                        "pause" => Control::Pause,
                        "stop" => Control::Stop,
                        _ => Control::Loop(if self.playhead().loop_range.is_some() {
                            None
                        } else {
                            Some([0., t.duration])
                        }),
                    },
                );
            }
            "audio" => return self.choose_audio(key, None),
            "relink" => return self.choose_audio(key, Some(arg.into())),
            "audition" => {
                #[cfg(target_arch = "wasm32")]
                media::enableTimelineAudio();
                self.sequence.media.audition = !self.sequence.media.audition
            }
            "tempo" => {
                t.tempo.retain(|p| (p.at - at).abs() > 1e-6);
                self.save_sequence(lib)?
            }
            "lane" => {
                self.sequence.lane = Some(arg.into());
                self.sequence.clip = None
            }
            "point" | "segment" => {
                let (id, index) = arg.rsplit_once(':').ok_or("Choose a key")?;
                let k = t
                    .lanes
                    .iter()
                    .find(|l| l.id == id)
                    .and_then(|l| l.keys.get(index.parse::<usize>().ok()?))
                    .ok_or("Missing key")?;
                self.sequence.lane = Some(id.into());
                self.sequence.clip = None;
                return self.play_control(&key, Control::Seek(k.at));
            }
            "clip" => {
                self.sequence.clip = Some(arg.into());
                self.sequence.lane = None
            }
            "link" => {
                let duration = lib.timelines.get(arg).ok_or("Missing timeline")?.duration;
                let i = id()?;
                let t = lib.timelines.get_mut(&key).unwrap();
                t.clips
                    .push(clip(i.clone(), Source::Timeline(arg.into()), at, duration));
                t.duration = t.duration.max(at + duration);
                self.save_sequence(lib)?;
                self.sequence.clip = Some(i);
                self.sequence.lane = None;
            }
            "parameter" => {
                let rows = self
                    .automation_targets()
                    .iter()
                    .enumerate()
                    .map(|(i, d)| {
                        (
                            format!("seq:add:{i}"),
                            format!("{} · {} / {}", d.label, d.fixture, d.reference.instance),
                        )
                    })
                    .collect::<Vec<_>>();
                if rows.is_empty() {
                    return Err("Expose a Block parameter in the Inspector first".into());
                }
                self.menu(rows)
            }
            "add" => {
                let d = self
                    .automation_targets()
                    .into_iter()
                    .nth(arg.parse().map_err(|_| "Invalid target")?)
                    .ok_or("Missing parameter")?;
                if t.lanes.iter().any(|l| l.target == d.reference) {
                    return Err("Parameter already has a lane".into());
                }
                let i = id()?;
                let mut l = Lane {
                    id: i.clone(),
                    target: d.reference,
                    keys: vec![],
                    stack: None,
                    muted: false,
                };
                put(
                    &mut l,
                    at,
                    d.typed_value.ok_or("No starting value")?,
                    d.kind == "float",
                );
                t.lanes.push(l);
                self.save_sequence(lib)?;
                self.sequence.lane = Some(i);
                self.sequence.clip = None;
            }
            "fork" => {
                lib.make_independent(&key, arg, &id()?)?;
                self.save_sequence(lib)?
            }
            "loopclip" | "muteclip" | "deleteclip" => {
                let n = t
                    .clips
                    .iter()
                    .position(|c| Some(&c.id) == self.sequence.clip.as_ref())
                    .ok_or("Missing clip")?;
                let c = &mut t.clips[n];
                match op {
                    "loopclip" => c.looped = !c.looped,
                    "muteclip" => c.muted = !c.muted,
                    _ => {
                        t.clips.remove(n);
                    }
                }
                self.save_sequence(lib)?
            }
            _ => {
                let n = t
                    .lanes
                    .iter()
                    .position(|l| Some(&l.id) == self.sequence.lane.as_ref())
                    .ok_or("Choose a lane")?;
                let l = &mut t.lanes[n];
                match op {
                    "transition" => {
                        if !self.automation_targets().iter().any(|d| {
                            d.reference == l.target
                                && matches!(d.kind.as_str(), "float" | "integer")
                        }) {
                            return Err("Discrete values hold until the next key".into());
                        }
                        let i = segment(l, at).ok_or("Choose a segment between two keys")?;
                        let (_, linear, ease) = *TRANSITIONS
                            .get(arg.parse::<usize>().map_err(|_| "Invalid transition")?)
                            .ok_or("Invalid transition")?;
                        l.keys[i].linear = linear;
                        l.keys[i].ease = ease;
                    }
                    "release" => {
                        return self.play_control(&key, Control::Release(l.target.clone()));
                    }
                    "previous" | "next" => {
                        let keyframe = if op == "next" {
                            l.keys.iter().find(|v| v.at > at + 1e-6)
                        } else {
                            l.keys.iter().rev().find(|v| v.at < at - 1e-6)
                        };
                        let dest = keyframe.ok_or("No more keys in this direction")?.at;
                        return self.play_control(&key, Control::Seek(dest));
                    }
                    "key" => return self.sequence_write("value", self.sequence_read("value")),
                    "direct" => l.keys.clear(),
                    "unkey" => l.keys.retain(|p| (p.at - at).abs() > 1e-6),
                    "mute" => l.muted = !l.muted,
                    "delete" => {
                        t.lanes.remove(n);
                    }
                    "stack" => {
                        let mut rows = vec![
                            ("seq:detach".into(), "Remove stack".into()),
                            ("seq:copy".into(), "Copy active Stack".into()),
                        ];
                        for item in schema_rs::recipes::registry()["recipes"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter(|r| r["output"] == "value")
                        {
                            let name = item["id"].as_str().unwrap_or_default();
                            if let Ok(root) = modulation_recipe(name) {
                                let mut probe = Library::default();
                                let mut test = t.clone();
                                test.clips.clear();
                                test.lanes[n].stack = Some(Stack {
                                    root,
                                    name: name.into(),
                                    enabled: true,
                                });
                                probe.timelines.insert(key.clone(), test);
                                if probe.validate().is_ok() {
                                    rows.push((
                                        format!("seq:recipe:{name}"),
                                        item["title"].as_str().unwrap_or_default().into(),
                                    ))
                                }
                            }
                        }
                        self.menu(rows);
                        return Ok(());
                    }
                    "copy" => l.stack = Some(self.doc.stack().ok_or("Open a value Stack")?.clone()),
                    "recipe" => {
                        l.stack = Some(Stack {
                            root: modulation_recipe(arg)?,
                            name: arg.into(),
                            enabled: true,
                        })
                    }
                    "detach" => l.stack = None,
                    _ => return Err("Unknown timeline action".into()),
                }
                self.save_sequence(lib)?
            }
        }
        Ok(())
    }
}
