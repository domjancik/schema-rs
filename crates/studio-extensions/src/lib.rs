//! Activation contract for trusted, compiled Studio providers.
//! No project data, UI types, graphics or evaluator dependencies.
use std::collections::{BTreeMap, BTreeSet};

/// Object kinds and reference fields understood during copy and import.
pub struct ObjectRule {
    pub kinds: &'static [&'static str],
    pub node_fields: &'static [&'static str],
    pub fixture_fields: &'static [&'static str],
    pub reflect_mesh: bool,
}

pub const HOST_API: u16 = 1;
pub type Id = &'static str;
pub type Issues = BTreeMap<Id, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Desktop,
    Browser,
}

pub const BOTH: &[Platform] = &[Platform::Desktop, Platform::Browser];

#[derive(Clone, Copy, Debug)]
pub struct Manifest {
    pub id: Id,
    pub title: &'static str,
    pub command: &'static str,
    pub version: &'static str,
    pub api: (u16, u16),
    pub schema: u32,
    pub requires: &'static [Id],
    pub platforms: &'static [Platform],
}

#[derive(Default)]
pub struct Registry {
    installed: BTreeMap<Id, Manifest>,
    rejected: Issues,
    selected: BTreeSet<Id>,
    available: BTreeSet<Id>,
    suspended: Issues,
}

impl Registry {
    /// Only the host may allocate short command prefixes. Other providers
    /// use their qualified ID so a plugin cannot claim a core action.
    pub fn discover(
        modules: &[Manifest],
        platform: Platform,
        reserved_panels: &[&str],
        builtins: &[Manifest],
    ) -> Self {
        let mut r = Self::default();
        for m in modules {
            let builtin = builtins.iter().find(|b| b.id == m.id);
            let error = if m.version.trim().is_empty()
                || m.schema == 0
                || m.title.trim().is_empty()
                || m.title.contains(':')
                || m.command.is_empty()
                || m.command.contains(':')
                || !m.id.contains('.')
                || !m.id.split('.').all(|s| {
                    !s.is_empty()
                        && s.bytes()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                }) {
                "Incomplete extension descriptor"
            } else if modules.iter().filter(|n| n.id == m.id).count() != 1 {
                "Duplicate extension ID"
            } else if !(m.api.0..=m.api.1).contains(&HOST_API) {
                "Update this extension for Studio API 1"
            } else if !m.platforms.contains(&platform) {
                "Unavailable on this platform"
            } else if builtin.is_some_and(|b| b.title != m.title || b.command != m.command)
                || builtin.is_none()
                    && (m.id.starts_with("schema.")
                        || reserved_panels.contains(&m.title)
                        || builtins
                            .iter()
                            .any(|b| b.title == m.title || b.command == m.command))
            {
                "Reserved Studio ID, panel or command"
            } else if builtin.is_none() && m.command != m.id {
                "Use the extension ID as its command prefix"
            } else {
                r.installed.insert(m.id, *m);
                continue;
            };
            r.rejected.insert(m.id, error.into());
        }
        // Invalid descriptors must not shadow an otherwise valid panel.
        let mut titles = BTreeMap::new();
        for m in r.installed.values() {
            if let Some(previous) = titles.insert(m.title, m.id) {
                for id in [previous, m.id] {
                    r.rejected.insert(id, "Duplicate extension panel".into());
                }
            }
        }
        r.installed.retain(|id, _| !r.rejected.contains_key(id));
        let mut valid = BTreeSet::new();
        loop {
            let count = valid.len();
            for m in r.installed.values() {
                if m.requires.iter().all(|id| valid.contains(id)) {
                    valid.insert(m.id);
                }
            }
            if valid.len() == count {
                break;
            }
        }
        r.installed.retain(|id, m| {
            if valid.contains(id) {
                return true;
            }
            r.rejected.insert(
                id,
                format!("Missing or cyclic dependency · {}", m.requires.join(", ")),
            );
            false
        });
        r.selected = valid.clone();
        r.available = valid;
        r
    }
    pub fn registered(&self, id: &str) -> bool {
        self.installed.contains_key(id)
    }
    pub fn enabled(&self, id: &str) -> bool {
        self.available.contains(id)
    }
    pub fn issue(&self, id: &str) -> Option<&String> {
        self.rejected.get(id).or_else(|| self.suspended.get(id))
    }
    pub fn select(&mut self, ids: BTreeSet<Id>) {
        self.selected = ids.into_iter().filter(|id| self.registered(id)).collect();
        self.resolve();
    }
    pub fn set(&mut self, id: &str, on: bool) -> Result<(), String> {
        if let Some(e) = self.issue(id) {
            return Err(e.clone());
        }
        let m = self.installed.get(id).ok_or("Unknown extension")?;
        if on {
            if let Some(dep) = m.requires.iter().find(|d| !self.enabled(d)) {
                return Err(format!("Enable {dep} first"));
            }
            self.selected.insert(m.id);
        } else {
            if let Some(dep) = self
                .installed
                .values()
                .find(|d| self.enabled(d.id) && d.requires.contains(&id))
            {
                return Err(format!("Disable {} first", dep.title));
            }
            self.selected.remove(id);
        }
        self.resolve();
        Ok(())
    }
    /// Project compatibility is temporary. Never let remounting data override
    /// an explicit session choice, even for a suspended dependent.
    pub fn mount(&mut self, mut issues: Issues) {
        loop {
            let count = issues.len();
            for m in self.installed.values() {
                if let Some(dep) = m.requires.iter().find(|id| issues.contains_key(*id)) {
                    issues
                        .entry(m.id)
                        .or_insert_with(|| format!("Unavailable dependency · {dep}"));
                }
            }
            if count == issues.len() {
                break;
            }
        }
        self.suspended = issues;
        self.resolve();
    }
    fn resolve(&mut self) {
        self.available.clear();
        loop {
            let count = self.available.len();
            for m in self.installed.values() {
                if self.selected.contains(m.id)
                    && !self.suspended.contains_key(m.id)
                    && m.requires.iter().all(|id| self.available.contains(id))
                {
                    self.available.insert(m.id);
                }
            }
            if self.available.len() == count {
                break;
            }
        }
        self.selected
            .retain(|id| self.available.contains(id) || self.suspended.contains_key(id));
    }
}
