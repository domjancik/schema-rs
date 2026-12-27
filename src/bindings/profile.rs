use crate::{
    engine::Command,
    model::{Authoring, Project, Result},
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub device: String,
    pub control: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Input,
    Feedback,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Message {
    Absolute(u8),
    Note(u8),
    Axis,
}

fn unit() -> [u8; 2] {
    [1, 1]
}
fn one() -> u8 {
    1
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub id: String,
    pub label: String,
    pub xy: [u8; 2],
    #[serde(default = "unit")]
    pub size: [u8; 2],
    pub message: Message,
    #[serde(default = "one")]
    pub channel: u8,
    #[serde(default)]
    pub axis: u8,
    #[serde(default)]
    pub legacy: Option<usize>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub version: u8,
    pub id: String,
    pub label: String,
    pub extent: [u8; 2],
    #[serde(default)]
    pub matches: Vec<String>,
    pub controls: Vec<Control>,
}
#[derive(Debug)]
pub struct Sample {
    pub source: Source,
    pub value: f64,
}

impl Profile {
    pub fn mpd218() -> Self {
        builtin("mpd218")
    }
    pub fn lpd8() -> Self {
        builtin("lpd8")
    }
    pub fn gamepad() -> Self {
        builtin("gamepad")
    }
    pub fn from_json(input: &str) -> Result<Self> {
        if input.len() > 262144 {
            return Err("Profile exceeds 256 KiB".into());
        }
        let profile: Self = serde_json::from_str(input).map_err(|e| e.to_string())?;
        profile.validate()?;
        Ok(profile)
    }
    pub fn validate(&self) -> Result<()> {
        let valid = |s: &str| {
            !s.is_empty() && s.len() <= 128 && s.trim() == s && !s.chars().any(char::is_control)
        };
        if self.version != 1
            || !valid(&self.id)
            || !valid(&self.label)
            || self.controls.is_empty()
            || self.controls.len() > 256
            || self.matches.len() > 64
        {
            return Err("Invalid controller profile version, identity or size".into());
        }
        let mut rules = HashSet::new();
        for rule in &self.matches {
            if !valid(rule) || !rules.insert(rule.to_lowercase()) {
                return Err("Invalid or repeated identity rule".into());
            }
        }
        let (mut ids, mut cells, mut messages, mut old) = (
            HashSet::new(),
            HashSet::new(),
            HashSet::new(),
            HashSet::new(),
        );
        for c in &self.controls {
            if !valid(&c.id)
                || !valid(&c.label)
                || !ids.insert(&c.id)
                || c.legacy.is_some_and(|i| !old.insert(i))
            {
                return Err("Invalid or duplicate control identity".into());
            }
            let address = match c.message {
                Message::Axis if c.channel == 1 => c.axis,
                Message::Note(n) | Message::Absolute(n)
                    if n <= 127 && c.axis == 0 && (1..=16).contains(&c.channel) =>
                {
                    c.channel
                }
                _ => return Err("Invalid controller message".into()),
            };
            if !messages.insert((address, c.message)) {
                return Err("Ambiguous controller message".into());
            }
            if (0..2).any(|i| {
                c.size[i] == 0
                    || c.xy[i]
                        .checked_add(c.size[i])
                        .is_none_or(|v| v > self.extent[i])
            }) {
                return Err("Control outside profile extent".into());
            }
            for x in c.xy[0]..c.xy[0] + c.size[0] {
                for y in c.xy[1]..c.xy[1] + c.size[1] {
                    if !cells.insert((x, y)) {
                        return Err("Overlapping controller cells".into());
                    }
                }
            }
        }
        Ok(())
    }
    fn source(&self, c: &Control) -> Source {
        Source {
            device: self.id.clone(),
            control: c.id.clone(),
        }
    }
    pub fn legacy(&self, index: usize) -> Result<Source> {
        let mut matches = self.controls.iter().filter(|c| c.legacy == Some(index));
        match (matches.next(), matches.next()) {
            (Some(c), None) => Ok(self.source(c)),
            _ => Err("Select a unique legacy mapping explicitly".into()),
        }
    }
    pub fn axis(&self, signed: f64, origin: Origin) -> Option<Sample> {
        self.axis_at(0, signed, origin)
    }
    pub fn axis_at(&self, axis: u8, signed: f64, origin: Origin) -> Option<Sample> {
        if origin == Origin::Feedback || !(-1. ..=1.).contains(&signed) {
            return None;
        }
        let c = self
            .controls
            .iter()
            .find(|c| c.message == Message::Axis && c.axis == axis)?;
        Some(Sample {
            source: self.source(c),
            value: (signed + 1.) / 2.,
        })
    }
    pub fn decode(&self, [status, key, data]: [u8; 3], origin: Origin) -> Option<Sample> {
        if origin == Origin::Feedback || data > 127 || key > 127 {
            return None;
        }
        self.controls.iter().find_map(|c| {
            if status % 16 + 1 != c.channel {
                return None;
            }
            let value = match (status & 0xf0, c.message) {
                (0xb0, Message::Absolute(n)) if n == key => f64::from(data) / 127.,
                (0x90, Message::Note(n)) if n == key => f64::from(data != 0),
                (0x80, Message::Note(n)) if n == key => 0.,
                _ => return None,
            };
            Some(Sample {
                source: self.source(c),
                value,
            })
        })
    }
}

const KEY: &str = "controller_profiles";
pub(super) fn bundled() -> &'static [Profile] {
    static DATA: std::sync::OnceLock<Vec<Profile>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("profiles.json")).expect("bundled controller profiles")
    })
}
fn builtin(id: &str) -> Profile {
    bundled()
        .iter()
        .find(|p| p.id == id)
        .expect("bundled profile")
        .clone()
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Registry {
    version: u8,
    selected: Option<String>,
    pub(super) custom: Vec<Profile>,
}
pub(super) fn read(a: Option<&Authoring>) -> Result<Registry> {
    let Some(v) = a.and_then(|a| a.extra.get(KEY)) else {
        return Ok(Registry {
            version: 1,
            selected: None,
            custom: vec![],
        });
    };
    let r: Registry = serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
    if r.version != 1 || r.custom.len() > 64 {
        return Err("Invalid controller registry version or size".into());
    }
    let mut ids: HashSet<_> = bundled().iter().map(|p| &p.id).collect();
    for p in &r.custom {
        p.validate()?;
        if !ids.insert(&p.id) {
            return Err("Duplicate controller profile ID".into());
        }
    }
    if r.selected.as_ref().is_some_and(|s| !ids.contains(s)) {
        return Err("Selected controller does not exist".into());
    }
    Ok(r)
}
pub fn profiles(a: Option<&Authoring>) -> Result<Vec<Profile>> {
    let mut list = bundled().to_vec();
    list.extend(read(a)?.custom);
    Ok(list)
}
/// Identity rules are exact after trimming and case folding. Never pick a tie by list order.
pub fn recognize(a: Option<&Authoring>, identity: &str) -> Result<Option<Profile>> {
    let key = identity.trim().to_lowercase();
    let mut candidates = profiles(a)?
        .into_iter()
        .filter(|p| p.matches.iter().any(|m| m.to_lowercase() == key));
    let first = candidates.next();
    if candidates.next().is_some() {
        return Err("Multiple matching controllers. Select a profile".into());
    }
    Ok(first)
}
pub fn active_profile(a: Option<&Authoring>) -> Result<Profile> {
    let r = read(a)?;
    let Some(id) = r.selected else {
        return Ok(bundled()[0].clone());
    };
    Ok(bundled()
        .iter()
        .chain(&r.custom)
        .find(|p| p.id == id)
        .unwrap()
        .clone())
}
pub fn resolve_profile(a: Option<&Authoring>, identity: &str) -> Result<Option<Profile>> {
    if read(a)?.selected.is_some() {
        return active_profile(a).map(Some);
    }
    recognize(a, identity)
}
pub enum ProfileEdit {
    Select(String),
    Automatic,
    Import(Profile),
    Replace(Profile),
    Delete(String),
}
pub fn profile_edit(p: &Project, edit: ProfileEdit) -> Result<Command> {
    let mut r = read(p.authoring.as_ref())?;
    let mut draft = p.clone();
    match edit {
        ProfileEdit::Select(id) => r.selected = Some(id),
        ProfileEdit::Automatic => r.selected = None,
        ProfileEdit::Import(item) => r.custom.push(item),
        ProfileEdit::Replace(item) => {
            let slot = r
                .custom
                .iter_mut()
                .find(|v| v.id == item.id)
                .ok_or("Only custom profiles can be replaced")?;
            *slot = item;
        }
        ProfileEdit::Delete(id) => {
            let i = r
                .custom
                .iter()
                .position(|v| v.id == id)
                .ok_or("Only custom profiles can be deleted")?;
            if let Some(mut plans) = crate::performance::banks::Plans::read(p)? {
                if let Some(plan) = plans.devices.remove(&id) {
                    if !plan.pins.is_empty() {
                        return Err(format!(
                            "Remove pinned controls from {id} before deleting its profile"
                        ));
                    }
                    if let Some(bank) = plan.banks.iter().find(|b| !b.controls.is_empty()) {
                        return Err(format!(
                            "Remove control mappings from {id} bank {} before deleting its profile",
                            bank.id
                        ));
                    }
                    plans.write_authoring(&mut draft.authoring)?;
                }
            }
            if let Some(binding) = super::assignments(p)?
                .iter()
                .find(|b| b.source.device == id)
            {
                return Err(format!(
                    "Remove assignment {} from {id} before deleting its profile",
                    binding.id
                ));
            }
            r.custom.remove(i);
            if r.selected.as_ref() == Some(&id) {
                r.selected = None;
            }
        }
    }
    let a = draft.authoring.get_or_insert_with(|| Authoring {
        version: 1,
        palette: None,
        show: None,
        led: None,
        extra: Default::default(),
    });
    a.extra.insert(
        KEY.into(),
        serde_json::to_value(r).map_err(|e| e.to_string())?,
    );
    validate_profiles(&draft)?;
    super::assignments(&draft)?;
    Ok(Command::SetAuthoring {
        authoring: draft.authoring,
    })
}
pub(crate) fn validate_profiles(p: &Project) -> Result<()> {
    let r = read(p.authoring.as_ref())?;
    if let Some(plans) = crate::performance::banks::Plans::read(p)? {
        for (id, plan) in plans.devices {
            let profile = bundled()
                .iter()
                .chain(&r.custom)
                .find(|v| v.id == id)
                .ok_or("Unknown bank device")?;
            for key in plan
                .pins
                .keys()
                .chain(plan.banks.iter().flat_map(|b| b.controls.keys()))
            {
                if !profile.controls.iter().any(|c| &c.id == key) {
                    return Err(format!("Unknown bank control {id}/{key}"));
                }
            }
        }
    }
    Ok(())
}
