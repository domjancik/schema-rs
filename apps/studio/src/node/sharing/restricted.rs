//! Credentials travel on a private native channel, never in Jobs, Readout,
//! URLs, session saves, button labels or the accessibility tree.
use super::*;
use schema_rs::parameters::{ParameterRef, catalogue, remote_writable};
use std::time::{Duration, Instant};
#[cfg(target_os = "windows")]
fn copy_secret(secret: &str) -> bool {
    bridge::copy_text(secret)
}
#[cfg(not(target_os = "windows"))]
fn copy_secret(secret: &str) -> bool {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    #[cfg(target_os = "macos")]
    let mut cmd = Command::new("/usr/bin/pbcopy");
    #[cfg(not(target_os = "macos"))]
    let mut cmd = Command::new("/usr/bin/wl-copy");
    let Ok(mut child) = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let sent = child
        .stdin
        .take()
        .is_some_and(|mut input| input.write_all(secret.as_bytes()).is_ok());
    child.wait().is_ok_and(|s| s.success()) && sent
}
// Keeping the receiver lets Studio notice host-side revocation without retaining the token.
type Issued = Result<(String, mpsc::Receiver<()>), String>;
type Reply = mpsc::Sender<Issued>;
use schema_rs::remote::{InstrumentScope, scope_targets};

pub(crate) struct GrantRequest {
    pub slot: usize,
    pub issue: Option<(Reviewed, String, Reply)>,
}

/// Compare what the operator actually approved. A value edit can change
/// the document serial without changing this authorization.
#[derive(PartialEq)]
pub(crate) struct Reviewed {
    pub scope: InstrumentScope,
    targets: Vec<ParameterRef>,
    surface: Option<schema_rs::model::Stack>,
    tabs: Option<Vec<schema_rs::surface_tabs::Tab>>,
}
impl Reviewed {
    pub(crate) fn new(scope: InstrumentScope, project: &Project) -> Result<Self, String> {
        let targets = scope_targets(project, &scope)?;
        let surface = if scope == InstrumentScope::Surface {
            schema_rs::surface::load(project.authoring.as_ref())?
        } else {
            None
        };
        Ok(Self {
            tabs: surface
                .as_ref()
                .and_then(|s| schema_rs::surface_tabs::labels(project.authoring.as_ref(), s)),
            scope,
            targets,
            surface,
        })
    }
    pub(crate) fn current(&self, project: &Project) -> bool {
        Self::new(self.scope.clone(), project).is_ok_and(|next| &next == self)
    }
}

#[derive(Default)]
enum Selection {
    #[default]
    Surface,
    Instrument(Option<String>),
    Parameter(Option<ParameterRef>),
}
impl Selection {
    fn scope(&self) -> Result<InstrumentScope, String> {
        match self {
            Self::Surface => Ok(InstrumentScope::Surface),
            Self::Instrument(id) => Ok(InstrumentScope::Instrument(
                id.clone().ok_or("Choose an instrument")?,
            )),
            Self::Parameter(r) => Ok(InstrumentScope::Parameter(
                r.clone().ok_or("Choose a parameter")?,
            )),
        }
    }
    fn review(&self, doc: &Doc) -> Result<(String, Reviewed), String> {
        let scope = self.scope()?;
        let project = doc.authored()?;
        let reviewed = Reviewed::new(scope.clone(), &project)?;
        let count = reviewed.targets.len();
        let noun = if count == 1 {
            "parameter"
        } else {
            "parameters"
        };
        let summary = match scope {
            InstrumentScope::Surface => match &reviewed.tabs {
                Some(tabs) => format!("All {} tabs · {count} {noun} · widgets only", tabs.len()),
                None => format!("Surface · {count} {noun} · widgets only"),
            },
            InstrumentScope::Instrument(id) => format!("{id} · {count} {noun}"),
            InstrumentScope::Parameter(r) => catalogue(&project)
                .into_iter()
                .find(|d| d.reference == r)
                .map(|d| format!("{} · {} · {}", d.label, d.kind, d.reference.instance))
                .ok_or("Missing parameter")?,
        };
        Ok((summary, reviewed))
    }
}
#[derive(Default)]
pub(super) struct Handoff {
    slot: usize,
    preview: bool,
    selection: Selection,
    review: Option<(u64, Result<String, String>)>,
    assigned: [Option<(String, mpsc::Receiver<()>)>; 2],
    pending: Option<(mpsc::Receiver<Issued>, String)>,
    secret: Option<(String, Instant)>,
    notice: String,
}
impl Handoff {
    #[cfg(all(test, target_os = "windows"))]
    pub(super) fn assigned(&self, index: usize) -> bool {
        self.assigned[index].is_some()
    }
    fn origin(&self) -> String {
        let sites = origins();
        sites[if self.preview { 0 } else { sites.len() - 1 }].clone()
    }
    fn select(&mut self, selection: Selection) {
        self.selection = selection;
        self.review = None;
        self.secret = None;
        self.notice.clear();
    }
    pub(super) fn review(&mut self, doc: &Doc, serial: u64) {
        if self.review.as_ref().is_none_or(|(seen, _)| *seen != serial) {
            self.review = Some((serial, self.selection.review(doc).map(|r| r.0)));
        }
    }
    pub(super) fn poll(&mut self) {
        for (index, assignment) in self.assigned.iter_mut().enumerate() {
            if assignment.as_ref().is_some_and(|(_, life)| {
                matches!(life.try_recv(), Err(mpsc::TryRecvError::Disconnected))
            }) {
                *assignment = None;
                if self.slot == index {
                    self.secret = None;
                    self.notice = "Access ended · review before reissuing".into();
                }
            }
        }
        if self
            .secret
            .as_ref()
            .is_some_and(|(_, at)| at.elapsed() > Duration::from_secs(60))
        {
            self.secret = None;
            self.notice = "Copy window closed · reissue if needed".into();
        }
        let Some((rx, label)) = &self.pending else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok((token, life))) => {
                self.assigned[self.slot] = Some((label.clone(), life));
                self.secret = Some((token, Instant::now()));
                self.notice = "Token ready for 60 s · keep private".into()
            }
            Ok(Err(e)) => self.notice = e,
            Err(mpsc::TryRecvError::Disconnected) => self.notice = "Host unavailable".into(),
            Err(mpsc::TryRecvError::Empty) => return,
        }
        self.pending = None;
    }
    pub(super) fn paint(&self, c: &mut Canvas, row: &mut impl FnMut(f32) -> Box2) {
        c.section(
            row(28.),
            "sliders-horizontal",
            "Instrument access",
            "Restricted",
        );
        let q = row(36.);
        for (i, name) in ["Phone", "Tablet"].iter().enumerate() {
            c.btn(
                q.part(i as f32 * q.w / 2., 0., q.w / 2. - 3., 31.),
                format!("share:restricted:slot:{i}"),
                name,
                self.slot == i,
            )
        }
        if let Some((name, _)) = &self.assigned[self.slot] {
            c.caption(row(23.), &format!("Assigned · {name}"), 12., MINT);
            c.action(
                row(31.),
                "share:restricted:revoke",
                "x",
                "Revoke access",
                GOLD,
            );
        }
        let q = row(38.);
        let selected = match self.selection {
            Selection::Surface => 0,
            Selection::Instrument(_) => 1,
            Selection::Parameter(_) => 2,
        };
        for (i, name) in ["Surface", "Instrument", "Parameter"].iter().enumerate() {
            c.btn(
                q.part(i as f32 * q.w / 3., 0., q.w / 3. - 3., 33.),
                format!("share:restricted:scope:{i}"),
                name,
                selected == i,
            )
        }
        let review = self.review.as_ref().map(|(_, result)| result.as_ref());
        if selected != 0 {
            let placeholder = if selected == 1 {
                "Choose instrument…"
            } else {
                "Choose parameter…"
            };
            c.btn(
                row(34.),
                "share:restricted:choose",
                review
                    .and_then(Result::ok)
                    .map_or(placeholder, String::as_str),
                false,
            );
        }
        if let Some(Ok(name)) = review {
            let hint = match selected {
                0 => name.as_str(),
                1 => "Eligible exposed controls · read and edit",
                _ => "One control · read and edit",
            };
            c.caption(row(24.), hint, 12., DIM);
            if selected == 0 {
                c.caption(row(23.), "Widget edits affect the project", 12., GOLD);
            }
            c.btn(row(32.), "share:restricted:origin", &self.origin(), false);
            c.caption(row(23.), "Open /instrument.html on this site", 12., DIM);
            c.action(
                row(35.),
                "share:restricted:issue",
                "key",
                if self.assigned[self.slot].is_some() {
                    "Issue replacement token"
                } else {
                    "Issue token"
                },
                MINT,
            );
        } else if let Some(Err(reason)) = review {
            if self.selection.scope().is_ok() {
                c.caption(row(26.), reason, 12., GOLD);
            }
            if selected == 0 {
                c.action(
                    row(32.),
                    "share:restricted:surface",
                    "paddles",
                    "Open instrument surface",
                    MINT,
                );
            }
        }
        if self.secret.is_some() {
            c.btn(
                row(34.),
                "share:restricted:copy",
                "Copy token once · clipboard",
                true,
            );
        }
        if !self.notice.is_empty() {
            c.caption(row(24.), &self.notice, 12., GOLD);
        }
        row(12.);
    }
}
impl Studio {
    pub(super) fn restricted_action(&mut self, op: &str) -> Result<(), String> {
        if !self.sharing.running {
            return Err("Start Remote access in Node before sharing controls".into());
        }
        let h = &mut self.sharing.restricted;
        h.poll();
        if h.pending.is_some() {
            return Err("Waiting for the host".into());
        }
        if op == "surface" {
            return self.instrument_action("surface");
        }
        if op == "choose" {
            let instrument = matches!(h.selection, Selection::Instrument(_));
            let mut seen = BTreeSet::new();
            let mut rows = vec![];
            let project = &self.doc.project;
            for d in catalogue(project)
                .into_iter()
                .filter(|d| remote_writable(project, d))
            {
                let id = &d.reference.instance;
                if instrument {
                    if seen.insert(id.clone()) {
                        rows.push((
                            format!("share:restricted:instrument:{id}"),
                            format!("{} · {id}", self.parameter_context(&d)),
                        ));
                    }
                } else {
                    rows.push((
                        format!(
                            "share:restricted:target:{}",
                            instruments::token(&d.reference)
                        ),
                        format!("{} · {} · {id}", self.parameter_name(&d), d.kind),
                    ));
                }
            }
            if rows.is_empty() {
                return Err("Expose a writable parameter outside a Setup stack first".into());
            }
            self.menu(rows);
            return Ok(());
        }
        if let Some(key) = op.strip_prefix("target:") {
            let d = catalogue(&self.doc.project)
                .into_iter()
                .find(|d| {
                    remote_writable(&self.doc.project, d) && instruments::token(&d.reference) == key
                })
                .ok_or("Control unavailable for remote access")?;
            h.select(Selection::Parameter(Some(d.reference)));
            self.sharing.settings = true;
            self.action("open:Node");
            return Ok(());
        }
        if let Some(id) = op.strip_prefix("instrument:") {
            let selection = Selection::Instrument(Some(id.into()));
            selection.review(&self.doc)?;
            h.select(selection);
            return Ok(());
        }
        if op == "copy" {
            let (secret, _) = h.secret.take().ok_or("Reissue the token")?;
            if !copy_secret(&secret) {
                return Err("Clipboard unavailable · revoke or reissue token".into());
            }
            h.notice = "Copied · clear clipboard after pairing".into();
            return Ok(());
        }
        h.secret = None;
        h.notice.clear();
        match op {
            "slot:0" | "slot:1" => {
                h.slot = usize::from(op == "slot:1");
                h.select(Selection::Surface);
            }
            "scope:0" => h.select(Selection::Surface),
            "scope:1" => h.select(Selection::Instrument(None)),
            "scope:2" => h.select(Selection::Parameter(None)),
            "origin" => h.preview = !h.preview,
            "issue" | "revoke" => {
                let issue = if op == "issue" {
                    let (summary, reviewed) = h.selection.review(&self.doc)?;
                    let (tx, rx) = mpsc::channel();
                    self.sharing.hidden = true;
                    h.pending = Some((rx, summary));
                    Some((reviewed, h.origin(), tx))
                } else {
                    None
                };
                self.link
                    .grants
                    .send(GrantRequest {
                        slot: h.slot,
                        issue,
                    })
                    .map_err(|_| "Host unavailable")?;
                if op == "revoke" {
                    h.assigned[h.slot] = None;
                }
                h.notice = if op == "issue" {
                    "Issuing…"
                } else {
                    "Revocation requested"
                }
                .into();
            }
            _ => return Err("Unknown assignment action".into()),
        }
        Ok(())
    }
}
