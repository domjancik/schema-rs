use super::*;
use crate::{
    engine::Command,
    model::{Node, Project, Stack},
    parameters::{self, Descriptor, Gesture, ParameterEdit},
    surface,
};
use std::{collections::BTreeSet, sync::atomic::AtomicU64};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum InstrumentScope {
    #[default]
    Surface,
    Instrument(String),
    Parameter(ParameterRef),
}

struct Stroke {
    id: u64,
    start: u64,
    touched: Instant,
}
pub(super) struct Approval {
    layout: Option<Stack>,
    pub(super) tabs: Option<Vec<crate::surface_tabs::Tab>>,
    instance: Option<String>,
    definitions: Vec<Descriptor>,
    revision: AtomicU64,
    stroke: Mutex<Option<Stroke>>,
}
impl Assignment {
    pub(super) fn surface(&self) -> Option<&Stack> {
        self.approval.as_ref()?.layout.as_ref()
    }
    pub(super) fn public_layout(&self) -> Option<Stack> {
        fn clean(n: &mut Node) -> Option<()> {
            for key in ["Target", "X", "Y"] {
                if let Some(raw) = n.properties.get_mut(key) {
                    *raw = json!(surface::target(raw).ok()?);
                }
            }
            if n.behavior == "Button" && n.properties["Action"] != "reset" {
                let button = surface::button(n).ok()?;
                let mut action = json!(button);
                if button.component.is_none() {
                    action.as_object_mut()?.remove("component");
                }
                n.properties.insert("Action".into(), action);
            }
            for child in n.children.iter_mut().chain(n.drivers.values_mut()) {
                clean(child)?;
            }
            Some(())
        }
        let mut stack = self.surface()?.clone();
        clean(&mut stack.root)?;
        Some(stack)
    }
    pub(super) fn instance(&self) -> Option<&str> {
        self.approval.as_ref()?.instance.as_deref()
    }
}
fn inspect(
    p: &Project,
    n: &Node,
    rows: &[Descriptor],
    ids: &mut BTreeSet<ParameterRef>,
) -> Result<(), String> {
    if n.properties.contains_key("Shared") {
        let shared = surface::Shared::from_node(n)?;
        for d in shared.resolve(rows)? {
            if !parameters::remote_writable(p, d) {
                return Err("Shared target unavailable remotely".into());
            }
            ids.insert(d.reference.clone());
        }
    }
    for key in ["Target", "X", "Y"] {
        if let Some(v) = n.properties.get(key) {
            let r = surface::target(v)?;
            let d = rows
                .iter()
                .find(|d| d.reference == r)
                .ok_or("Missing surface parameter")?;
            match n.behavior.as_str() {
                "Slider" | "XY Pad" if d.value.is_none() => {
                    return Err("Numeric control required".into())
                }
                "Button" => {
                    parameters::validate_button(p, &r, &surface::button(n)?)?;
                }
                _ => {}
            }
            ids.insert(r);
        }
    }
    for c in n.children.iter().chain(n.drivers.values()) {
        inspect(p, c, rows, ids)?
    }
    Ok(())
}
fn definitions(
    p: &Project,
    ids: &BTreeSet<ParameterRef>,
    rows: Vec<Descriptor>,
) -> Vec<Descriptor> {
    rows.into_iter()
        .filter(|d| ids.contains(&d.reference) && parameters::remote_writable(p, d))
        .map(|mut d| {
            d.value = None;
            d.typed_value = None;
            d
        })
        .collect()
}
fn approve(
    p: &Project,
    scope: &InstrumentScope,
) -> Result<(BTreeSet<ParameterRef>, Approval), String> {
    let rows = parameters::catalogue(p);
    let mut ids = BTreeSet::new();
    let mut layout = None;
    let mut instance = None;
    match scope {
        InstrumentScope::Surface => {
            let s = surface::load(p.authoring.as_ref())?
                .filter(|s| s.enabled)
                .ok_or("No enabled surface")?;
            inspect(p, &s.root, &rows, &mut ids)?;
            layout = Some(s);
        }
        InstrumentScope::Instrument(id) => {
            instance = Some(id.clone());
            ids.extend(
                rows.iter()
                    .filter(|d| &d.reference.instance == id && parameters::remote_writable(p, d))
                    .map(|d| d.reference.clone()),
            )
        }
        InstrumentScope::Parameter(r) => {
            ids.insert(r.clone());
        }
    }
    let definitions = definitions(p, &ids, rows);
    if ids.is_empty() || definitions.len() != ids.len() {
        return Err("Missing or local-only controller target".into());
    }
    Ok((
        ids,
        Approval {
            tabs: layout
                .as_ref()
                .and_then(|s| crate::surface_tabs::labels(p.authoring.as_ref(), s)),
            layout,
            instance,
            definitions,
            revision: AtomicU64::new(u64::MAX),
            stroke: Mutex::default(),
        },
    ))
}
pub fn scope_targets(p: &Project, scope: &InstrumentScope) -> Result<Vec<ParameterRef>, String> {
    Ok(approve(p, scope)?
        .1
        .definitions
        .into_iter()
        .map(|d| d.reference)
        .collect())
}
impl Server {
    pub fn issue_scoped_token(
        &self,
        owner: &str,
        origin: Option<String>,
        project: &Project,
        scope: InstrumentScope,
    ) -> Result<InstrumentGrant, String> {
        if owner.trim().is_empty()
            || origin
                .as_ref()
                .is_some_and(|o| !self.gateway.origins.contains(o))
        {
            return Err("Expected owner and enabled origin".into());
        }
        let (targets, approval) = approve(project, &scope)?;
        self.gateway.issue(
            origin,
            Some(Arc::new(Assignment {
                owner: owner.into(),
                targets,
                approval: Some(approval),
                read: AtomicBool::new(false),
            })),
        )
    }
}
impl Grant {
    pub(super) fn check_scope(&self, e: &Engine) -> Result<(), (StatusCode, String)> {
        let Some(s) = self.targets.as_ref() else {
            return Ok(());
        };
        let Some(a) = &s.approval else { return Ok(()) };
        // A replaced session can reuse a revision. Recheck each request.
        {
            let p = e.project();
            if a.layout.as_ref().is_some_and(|stack| {
                surface::load(p.authoring.as_ref()).ok().flatten().as_ref() != Some(stack)
                    || crate::surface_tabs::labels(p.authoring.as_ref(), stack) != a.tabs
            }) || definitions(p, &s.targets, parameters::catalogue(p)) != a.definitions
            {
                self.revoke();
            } else {
                a.revision.store(e.revision(), Ordering::Release)
            }
        }
        if self.valid() {
            Ok(())
        } else {
            Err((StatusCode::UNAUTHORIZED, "Controller approval ended".into()))
        }
    }
}
impl Gateway {
    pub(super) fn check_scopes(&self, e: &Engine) {
        let pending: Vec<_> = self
            .sessions
            .lock()
            .unwrap()
            .values()
            .filter(|g| {
                g.valid()
                    && g.targets
                        .as_ref()
                        .and_then(|s| s.approval.as_ref())
                        .is_some_and(|a| a.revision.load(Ordering::Acquire) != e.revision())
            })
            .cloned()
            .collect();
        for g in pending {
            let _ = g.check_scope(e);
        }
    }
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Widget,
}
#[derive(serde::Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Edge {
    Begin,
    Update,
    End,
    Cancel,
    Press,
    Heartbeat,
    Release,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Event {
    #[serde(rename = "action")]
    _action: Action,
    widget: u64,
    event: Edge,
    expected_revision: u64,
    sequence: u64,
    start_sequence: Option<u64>,
    position: Option<[f64; 2]>,
}
pub(super) fn execute(e: &mut Engine, g: &Grant, v: Event) -> Result<(), (StatusCode, String)> {
    g.check_scope(e)?;
    let forbidden = || (StatusCode::FORBIDDEN, "Approved widget required".into());
    let conflict = || {
        (
            StatusCode::CONFLICT,
            "Invalid or expired widget interaction".into(),
        )
    };
    let a = g
        .targets
        .as_ref()
        .and_then(|s| s.approval.as_ref())
        .ok_or_else(forbidden)?;
    let n = a
        .layout
        .as_ref()
        .and_then(|s| s.root.find(v.widget))
        .ok_or_else(forbidden)?;
    use Edge::*;
    let start = matches!(v.event, Press | Begin);
    let button = n.behavior == "Button";
    if button != matches!(v.event, Press | Release | Heartbeat)
        || !matches!(n.behavior.as_str(), "Slider" | "XY Pad" | "Button")
        || v.position.is_some() != matches!(v.event, Begin | Update | End)
        || start == v.start_sequence.is_some()
    {
        return Err(forbidden());
    }
    if v.expected_revision > e.revision()
        || v.expected_revision != e.revision() && !matches!(v.event, Release | Heartbeat | Cancel)
        || v.sequence <= g.sequence.load(Ordering::Acquire)
        || v.sequence > 9_007_199_254_740_991
    {
        return Err(conflict());
    }
    g.sequence.store(v.sequence, Ordering::Release);
    let owner = format!("@widget-{}", g.epoch);
    let mut stroke = a.stroke.lock().unwrap();
    if stroke
        .as_ref()
        .is_some_and(|s| s.touched.elapsed() >= Duration::from_secs(2))
    {
        *stroke = None;
    }
    match stroke.as_ref() {
        None if start => {}
        Some(s) if s.id == v.widget && Some(s.start) == v.start_sequence => {}
        _ => return Err(conflict()),
    }
    let result = if button {
        let r = surface::target(&n.properties["Target"]).map_err(|_| forbidden())?;
        if start {
            let b = surface::button(n).map_err(|_| forbidden())?;
            e.button_edge(
                &owner,
                r,
                &b,
                true,
                v.expected_revision,
                Some((g.clone(), v.sequence)),
            )
            .map(|_| ())
        } else {
            e.remote_button_edge(
                &owner,
                &r,
                g,
                v.start_sequence.unwrap(),
                matches!(v.event, Release),
            )
        }
    } else {
        motion(e, g, &owner, n, &v)
    };
    if result.is_err() || matches!(v.event, End | Cancel | Release) {
        e.gestures.cancel_widget(&owner);
        *stroke = None;
    } else {
        *stroke = Some(Stroke {
            id: v.widget,
            start: v.start_sequence.unwrap_or(v.sequence),
            touched: Instant::now(),
        })
    }
    result.map_err(|_| conflict())
}
fn motion(e: &mut Engine, g: &Grant, owner: &str, n: &Node, v: &Event) -> Result<(), String> {
    if matches!(v.event, Edge::Cancel) {
        return Ok(());
    }
    let pos = v.position.ok_or("Position required")?;
    if !pos.iter().all(|x| (0.0..=1.0).contains(x)) {
        return Err("Invalid position".into());
    }
    let rows = parameters::catalogue(e.project());
    let command = surface::edit(n, pos, &rows)?;
    let edits = match &command {
        Command::Batch { commands } => commands.as_slice(),
        one => std::slice::from_ref(one),
    };
    let mut changed = false;
    for c in edits {
        let Command::Parameter {
            edit: ParameterEdit::Set { reference, value },
        } = c
        else {
            return Err("Numeric edit required".into());
        };
        if matches!(v.event, Edge::End) {
            if e.drag(reference).is_none_or(|d| d.owner != owner) {
                return Err("Inactive drag".into());
            }
            changed |= rows
                .iter()
                .find(|d| d.reference == *reference)
                .and_then(|d| d.value)
                != Some(*value);
        } else {
            let event = if matches!(v.event, Edge::Begin) {
                Gesture::Begin { value: *value }
            } else {
                Gesture::Update { value: *value }
            };
            e.gesture(
                owner,
                reference.clone(),
                v.sequence,
                event,
                v.expected_revision,
                Some(g.clone()),
            )?;
        }
    }
    if matches!(v.event, Edge::End) && changed {
        e.remote_edit(command, false)?;
    }
    Ok(())
}
