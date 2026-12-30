//! Controller surface. All routes, including fixed bindings and pins, use
//! the same resolved profile as the gesture and its geometry.
use super::*;
use schema_rs::{
    bindings::{self, Binding, Effect, Message, Target},
    parameters::{Descriptor, ParameterRef},
    performance::banks::{Assignment, Bank, Plan, Plans, Router},
};

use schema_rs::bindings::Profile;
const OWNER: &str = "studio";

#[derive(Default)]
pub(super) struct Replica {
    // The virtual controller has its own explicit selection, independent of inspector focus.
    pub(super) bank: Option<String>,
    pub(super) selected: Option<String>,
}

struct Routes {
    profile: Profile,
    list: Vec<Binding>,
    plans: Plans,
    router: Option<Router>,
}
impl Routes {
    fn read(project: &Project, state: &Replica) -> Result<Self, String> {
        let profile = crate::controller_bindings::profile(project.authoring.as_ref())?;
        let list = bindings::assignments(project)?;
        let plans = Plans::read(project)?.unwrap_or_else(|| Plans {
            version: 1,
            devices: Default::default(),
        });
        let router = if let Some(plan) = plans.devices.get(&*profile.id) {
            let mut router = Router::new(plan.clone(), OWNER, 0)?;
            if let Some(bank) = &state.bank
                && plan.banks.iter().any(|b| b.id == *bank)
            {
                router.switch(OWNER, bank)?;
            }
            router.select(OWNER, state.selected.as_deref())?;
            Some(router)
        } else {
            None
        };
        Ok(Self {
            profile,
            list,
            plans,
            router,
        })
    }
    fn label<'a>(&'a self, id: &'a str) -> &'a str {
        self.profile
            .controls
            .iter()
            .find(|c| c.id == id)
            .map_or(id, |c| c.label.as_str())
    }
    fn plan(&self) -> Option<&Plan> {
        self.plans.devices.get(&*self.profile.id)
    }
    fn bank(&self) -> Option<&Bank> {
        let name = self.router.as_ref()?.bank();
        self.plan()?.banks.iter().find(|b| b.id == name)
    }
    fn binding(&self, id: &str) -> Result<Option<&Binding>, String> {
        let src = play::source(&self.profile, id);
        if let Some(router) = &self.router {
            let Some(key) = router.binding(id) else {
                return Ok(None);
            };
            let binding = self
                .list
                .iter()
                .find(|b| b.id == key && b.source == src)
                .ok_or("Missing bank assignment")?;
            if self.follows_selection(id)
                && !matches!(&binding.target, Target::Public(r)|Target::Button{reference:r,..} if Some(r.instance.as_str()) == router.selected())
            {
                return Err("Binding no longer belongs to selected instance".into());
            }
            return Ok(Some(binding));
        }
        let mut matches = self.list.iter().filter(|b| b.source == src);
        let first = matches.next();
        if matches.next().is_some() {
            return Err("More than one assignment · choose a bank".into());
        }
        Ok(first)
    }
    fn pad(&self, id: &str) -> bool {
        self.profile
            .controls
            .iter()
            .any(|c| c.id == id && matches!(c.message, Message::Note(_)))
    }
    fn destination(&self, id: &str, reference: &ParameterRef) -> Result<bool, String> {
        if !self.profile.controls.iter().any(|c| c.id == id) {
            return Err("Unknown control".into());
        }

        let previous = self.binding(id)?;
        if self.follows_selection(id)
            && (previous.is_none()
                || self.router.as_ref().and_then(|r| r.selected())
                    != Some(reference.instance.as_str()))
        {
            return Err("Choose the selected instance".into());
        }
        if previous.is_some_and(|b| !matches!(b.target, Target::Public(_) | Target::Button { .. }))
        {
            return Err("Unbind live or private control first".into());
        }
        Ok(previous.is_some())
    }
    fn follows_selection(&self, id: &str) -> bool {
        matches!(
            self.bank().and_then(|bank| bank.controls.get(id)),
            Some(Assignment::Selected(_))
        )
    }
    fn pinned(&self, id: &str) -> bool {
        self.plan().is_some_and(|p| p.pins.contains_key(id))
    }
    fn active_mut(&mut self) -> Result<&mut Bank, String> {
        let name = self.router.as_ref().ok_or("No active bank")?.bank();
        self.plans
            .devices
            .get_mut(&*self.profile.id)
            .and_then(|p| p.banks.iter_mut().find(|b| b.id == name))
            .ok_or_else(|| "Unknown bank".into())
    }
    fn add_bank(&mut self) -> Result<String, String> {
        if self.plan().is_none() {
            let mut controls = BTreeMap::new();
            for b in self
                .list
                .iter()
                .filter(|b| b.source.device == self.profile.id)
            {
                if controls
                    .insert(b.source.control.clone(), Assignment::Fixed(b.id.clone()))
                    .is_some()
                {
                    return Err("Resolve multiple fixed assignments before creating a bank".into());
                }
            }
            self.plans.devices.insert(
                self.profile.id.to_string(),
                Plan {
                    pins: Default::default(),
                    banks: vec![Bank {
                        id: "A".into(),
                        controls,
                    }],
                },
            );
        }
        let plan = self.plans.devices.get_mut(&*self.profile.id).unwrap();
        let name = (1usize..)
            .map(|i| {
                if i <= 26 {
                    ((b'A' + (i - 1) as u8) as char).to_string()
                } else {
                    format!("Bank {i}")
                }
            })
            .find(|name| !plan.banks.iter().any(|b| b.id == *name))
            .unwrap();
        plan.banks.push(Bank {
            id: name.clone(),
            controls: Default::default(),
        });
        Ok(name)
    }
    fn toggle_pin(&mut self, id: &str) -> Result<(), String> {
        if self.pinned(id) {
            let key = self
                .plans
                .devices
                .get_mut(&*self.profile.id)
                .unwrap()
                .pins
                .remove(id)
                .unwrap();
            self.active_mut()?
                .controls
                .insert(id.into(), Assignment::Fixed(key));
            return Ok(());
        }
        let active = self.bank().ok_or("Add a bank first")?;
        let Some(Assignment::Fixed(key)) = active.controls.get(id) else {
            return Err("Choose a fixed assignment first".into());
        };
        if self
            .plan()
            .unwrap()
            .banks
            .iter()
            .any(|b| b.id != active.id && b.controls.contains_key(id))
        {
            return Err("Another bank uses this control".into());
        }
        let key = key.clone();
        self.active_mut()?.controls.remove(id);
        self.plans
            .devices
            .get_mut(&*self.profile.id)
            .unwrap()
            .pins
            .insert(id.into(), key);
        Ok(())
    }
    fn command(self, project: &Project) -> Result<Command, String> {
        self.plans.validate()?;
        let Command::SetAuthoring {
            authoring: Some(mut authoring),
        } = bindings::store(project, self.list)?
        else {
            return Err("Missing controller metadata".into());
        };
        if self.plans.devices.contains_key(&*self.profile.id) {
            authoring
                .extra
                .insert("instrument_banks".into(), json!(self.plans));
        }
        Ok(Command::SetAuthoring {
            authoring: Some(authoring),
        })
    }
}

impl Studio {
    pub(crate) fn replica_binding(&self, id: &str) -> Result<Option<Binding>, String> {
        let project = self.doc.authored()?;
        let routes = Routes::read(&project, &self.tools.surface.replica)?;
        Ok(routes.binding(id)?.cloned())
    }

    pub(super) fn control_destination(
        &self,
        id: &str,
        reference: &ParameterRef,
    ) -> Result<(bool, String), String> {
        let routes = Routes::read(&self.doc.authored()?, &self.tools.surface.replica)?;
        if !routes.pad(id)
            && !catalogue(&self.doc.project)
                .iter()
                .any(|d| &d.reference == reference && typed::numeric(d))
        {
            return Err("Use a pad for this parameter".into());
        }
        Ok((
            routes.destination(id, reference)?,
            if routes.pad(id) {
                format!("{} · choose action", routes.label(id))
            } else {
                routes.label(id).into()
            },
        ))
    }
    pub(super) fn control_choices(
        &self,
        reference: &ParameterRef,
    ) -> Result<Vec<(String, String)>, String> {
        let routes = Routes::read(&self.doc.authored()?, &self.tools.surface.replica)?;
        let mut rows = Vec::new();
        let numeric = catalogue(&self.doc.project)
            .iter()
            .any(|d| &d.reference == reference && typed::numeric(d));
        for control in &routes.profile.controls {
            if matches!(control.message, Message::Note(_)) || !numeric {
                continue;
            }
            let id = &control.id;
            let Ok(occupied) = routes.destination(id, reference) else {
                continue;
            };
            let verb = if occupied { "Replace" } else { "Assign to" };
            rows.push((
                format!("event:surface:put:{}", json!([id, reference])),
                format!("{verb} {}", control.label),
            ));
        }
        Ok(rows)
    }
    pub(crate) fn replica_assign(
        &mut self,
        id: &str,
        reference: ParameterRef,
    ) -> Result<(), String> {
        self.assign_control(id, reference, None)
    }
    pub(super) fn assign_control(
        &mut self,
        id: &str,
        reference: ParameterRef,
        button: Option<schema_rs::parameters::Button>,
    ) -> Result<(), String> {
        self.check_controller_edit()?;
        self.cancel_instrument();

        let project = self.doc.authored()?;
        let mut routes = Routes::read(&project, &self.tools.surface.replica)?;
        routes.destination(id, &reference)?;
        let previous = routes.binding(id)?.cloned();
        if routes.pad(id) && button.is_none() {
            return self.setup_button(buttons::Destination::Pad(id.into()), reference);
        }
        if routes.pad(id) != button.is_some() {
            return Err("Controller changed".into());
        }
        if button.is_none()
            && !catalogue(&project)
                .iter()
                .any(|d| d.writable && d.reference == reference && typed::numeric(d))
        {
            return Err("Use a pad for this parameter".into());
        }
        let mut b = if let Some(b) = previous {
            b
        } else {
            let key = storage::new_id()?;
            if routes.router.is_some() {
                let bank = routes.active_mut()?;
                if bank.controls.contains_key(id) {
                    return Err("Select the routed instance first".into());
                }
                bank.controls
                    .insert(id.into(), Assignment::Fixed(key.clone()));
            }
            Binding {
                id: key,
                source: play::source(&routes.profile, id),
                target: Target::Public(reference.clone()),
                range: None,
                log: None,
            }
        };
        b.target = if let Some(button) = button {
            b.log = None;
            b.range = None;
            Target::Button { reference, button }
        } else {
            Target::Public(reference)
        };
        // Delegate validation and replacement to P2. Preserve ID, pin and overrides.
        let Command::SetAuthoring { authoring } = bindings::assign(&project, b)? else {
            return Err("Expected assignment metadata".into());
        };
        let mut updated = project;
        updated.authoring = authoring;
        routes.list = bindings::assignments(&updated)?;
        self.save_instrument_metadata(routes.command(&updated)?, "Assigned replica control")?;
        self.tools.surface.learn = None;
        self.tools.surface.pointer.control = id.into();
        Ok(())
    }

    pub(crate) fn replica_action(&mut self, op: &str) -> Result<(), String> {
        let project = self.doc.authored()?;
        let mut routes = Routes::read(&project, &self.tools.surface.replica)?;
        if matches!(op, "pin" | "unbind" | "add") {
            self.check_controller_edit()?;
        }
        let id = self.tools.surface.pointer.control.clone();
        if let Some(value) = op.strip_prefix("assign:") {
            let reference = serde_json::from_str(value).map_err(|_| "Unknown parameter")?;
            return self.replica_assign(&id, reference);
        }
        if op == "assign" {
            if id.is_empty() {
                return Err("Select a control first".into());
            }
            let mut rows: Vec<_> = catalogue(&project)
                .into_iter()
                .filter(|d| {
                    d.writable
                        && (routes.pad(&id) || typed::numeric(d))
                        && routes.destination(&id, &d.reference).is_ok()
                })
                .map(|d| {
                    (
                        format!("event:surface:replica:assign:{}", json!(d.reference)),
                        self.parameter_name(&d),
                    )
                })
                .collect();
            if let Some(Binding {
                target: Target::Button { reference, .. },
                ..
            }) = routes.binding(&id)?
            {
                rows.insert(
                    0,
                    (
                        format!("event:surface:replica:assign:{}", json!(reference)),
                        "Change button action…".into(),
                    ),
                );
            }

            if let Some(b) = routes.binding(&id)?
                && matches!(b.target, Target::Public(_) | Target::Button { .. })
                && !routes.follows_selection(&id)
                && !routes.pinned(&id)
            {
                rows.push((
                    "event:surface:replica:unbind".into(),
                    format!("Unassign {}", routes.label(&id)),
                ));
            }
            if rows.is_empty() {
                return Err("Expose a compatible parameter first".into());
            }
            self.menu(rows);
            return Ok(());
        }
        self.cancel_instrument();
        self.tools.surface.learn = None;
        if let Some(instance) = op.strip_prefix("select:") {
            self.tools.surface.replica.selected = (!instance.is_empty()).then(|| instance.into());
            return Ok(());
        }
        match op {
            "owner" => {
                let mut rows = vec![(
                    "event:surface:replica:select:".into(),
                    "Clear selection".into(),
                )];
                let mut seen = BTreeSet::new();
                for d in catalogue(&project) {
                    if seen.insert(d.reference.instance.clone()) {
                        let label = self.parameter_name(&d);
                        rows.push((
                            format!("event:surface:replica:select:{}", d.reference.instance),
                            label,
                        ))
                    }
                }
                self.menu(rows);
            }
            "prev" | "next" => {
                let plan = routes.plan().ok_or("Add a bank first")?;
                let current = routes.bank().ok_or("Unknown bank")?;
                let i = plan.banks.iter().position(|b| b.id == current.id).unwrap();
                let len = plan.banks.len();
                let next = if op == "prev" {
                    (i + len - 1) % len
                } else {
                    (i + 1) % len
                };
                self.tools.surface.replica.bank = Some(plan.banks[next].id.clone());
            }
            "add" => {
                let name = routes.add_bank()?;
                self.save_instrument_metadata(routes.command(&project)?, "Added replica bank")?;
                self.tools.surface.replica.bank = Some(name);
            }
            "unbind" => {
                if routes.follows_selection(&id) || routes.pinned(&id) {
                    return Err("Unpin or choose a fixed control first".into());
                }
                let b = routes.binding(&id)?.ok_or("Control no longer assigned")?;
                if !matches!(b.target, Target::Public(_) | Target::Button { .. }) {
                    return Err("Choose a public parameter".into());
                }
                let key = b.id.clone();
                if routes.plan().is_some() {
                    routes.active_mut()?.controls.remove(&id);
                }
                // Retain a binding still used by another bank or selected instance.
                if !routes.plans.devices.values().any(|p| {
                    p.pins.values().any(|k| k == &key)
                        || p.banks.iter().any(|bank| {
                            bank.controls.values().any(|a| match a {
                                Assignment::Fixed(k) => k == &key,
                                Assignment::Selected(m) => m.values().any(|k| k == &key),
                            })
                        })
                }) {
                    routes.list.retain(|b| b.id != key);
                }
                self.save_instrument_metadata(routes.command(&project)?, "Unassigned control")?;
            }
            "pin" => {
                routes.toggle_pin(&id)?;
                self.save_instrument_metadata(routes.command(&project)?, "Changed replica pin")?;
            }
            _ => return Err("Unknown replica action".into()),
        }
        Ok(())
    }
}

/// Invert the effective binding range for the accepted marker only. Never
/// limit the public value when a narrower control cannot reach it.
fn marker(d: &Descriptor, b: &Binding) -> Option<f32> {
    let v = d.value?;
    let [lo, hi] = b.range.unwrap_or([d.min, d.max]);
    if !(lo..=hi).contains(&v) {
        return None;
    }
    let log = b
        .log
        .unwrap_or(d.curve == schema_rs::parameters::Curve::Log);
    let f = |x: f64| if log { x.ln() } else { x };
    let t = (f(v) - f(lo)) / (f(hi) - f(lo));
    t.is_finite().then_some(t as f32)
}

fn columns(q: Box2, x: f32, w: f32) -> Box2 {
    q.part(x * q.w, 0., (w * q.w - 3.).max(0.), q.h)
}
fn choice(c: &mut Canvas, q: Box2, op: &str, name: &str, active: bool) {
    c.btn(q, format!("event:surface:replica:{op}"), name, active)
}
fn tip(center: P, radius: f32, value: f32) -> P {
    let angle = (value - 0.5) * 4.7;
    center + p(angle.sin(), -angle.cos()) * radius
}

impl Studio {
    pub(super) fn paint_replica(
        &self,
        c: &mut Canvas,
        area: Box2,
        items: &[Descriptor],
    ) -> Result<(), String> {
        let project = self.doc.authored()?;
        let routes = Routes::read(&project, &self.tools.surface.replica)?;
        let state = &self.tools.surface.pointer;
        let header = area.part(0., 0., area.w, 30.);
        let bank = routes.bank().map_or("Fixed", |b| b.id.as_str());
        let selected = self
            .tools
            .surface
            .replica
            .selected
            .as_ref()
            .and_then(|id| items.iter().find(|d| d.reference.instance == *id))
            .and_then(|d| self.doc.project.fixtures.iter().find(|f| f.id == d.fixture))
            .map_or("Instance", |f| f.name.as_str());
        if routes.plan().is_some() {
            choice(c, columns(header, 0., 0.13), "prev", "‹", false);
            choice(
                c,
                columns(header, 0.13, 0.28),
                "next",
                &format!("{bank}  ›"),
                true,
            );
        } else {
            c.caption(columns(header, 0., 0.41), "Virtual · Fixed", 12., DIM);
        }
        choice(c, columns(header, 0.41, 0.25), "add", "+ Bank", false);
        choice(c, columns(header, 0.66, 0.34), "owner", selected, false);

        // Keep sparse profiles within reach without changing cell proportions.
        let [cols, rows] = routes.profile.extent.map(f32::from);
        let width = area.w.min(cols * 136.);
        let height = (area.h - 122.).min(rows * 108.);
        let grid = area.part((area.w - width) * 0.5, 34., width, height);
        let mut detail = "Select a control to assign a parameter".to_string();
        let mut status = "Virtual input · swipe vertically to play".to_string();

        let mapping = self
            .drag
            .as_ref()
            .is_some_and(|d| d.moved && d.key.starts_with("instrument:parameter:"));
        for cell in surface::replica(&routes.profile, [grid.w, grid.h])? {
            let [x, y, w, h] = cell.bounds;
            let q = grid.part(x, y, w, h).inset(2f32.min(w.min(h) * 0.1));
            let caption = &cell.control.label;
            let id = &cell.control.id;
            let route = routes.binding(id);
            let binding = route.as_ref().ok().copied().flatten();
            let descriptor = binding.and_then(|b| match &b.target {
                Target::Public(r) | Target::Button { reference: r, .. } => {
                    items.iter().find(|d| d.reference == *r)
                }
                _ => None,
            });
            let pad = matches!(cell.control.message, Message::Note(_));
            let accepted = descriptor.zip(binding).and_then(|(d, b)| marker(d, b));
            let outside =
                !pad && descriptor.is_some_and(|d| d.value.is_some()) && accepted.is_none();

            let active = state.control == *id && !mapping;
            let pinned = routes.pinned(id);
            let tone = if outside || route.is_err() {
                0xffb347
            } else if active {
                MINT
            } else if binding.is_some() {
                BLUE
            } else {
                MUTED
            };
            let name = descriptor.map_or_else(
                || match binding.map(|b| &b.target) {
                    Some(Target::Live(_)) => "Live input".into(),
                    Some(Target::Private(_)) => "Private property".into(),
                    Some(_) => "Missing target".into(),
                    None if route.is_err() => "Repair routing".into(),
                    None => "Unassigned".into(),
                },
                |d| {
                    if let Some(Target::Button { button, .. }) = binding.map(|b| &b.target) {
                        return format!(
                            "{} · {} · {}",
                            d.label,
                            buttons::label(d, button),
                            typed::display(d, &typed::current(d))
                        );
                    }
                    format!(
                        "{} · {}",
                        d.label,
                        d.value
                            .map_or_else(|| "Missing".into(), |v| format!("{v:.3} {}", d.unit))
                    )
                },
            );
            let context = descriptor
                .map(|d| format!("{} · ", self.parameter_context(d)))
                .unwrap_or_default();
            let label = format!(
                "{caption} · {context}{name}{}",
                if pinned { " · pinned" } else { "" }
            );
            c.clip(q);
            if pad {
                c.outline(
                    q,
                    5.,
                    if active && state.physical == Some(1.) {
                        BLUE
                    } else {
                        BASE
                    },
                    tone,
                );
                let pressed = active && state.physical == Some(1.);
                if binding.is_some() && !pressed {
                    c.fill(q.inset(3.), 4., panel_kit::blend(BASE, tone, 16))
                }
                let action = descriptor.zip(binding).and_then(|(d, b)| {
                    if let Target::Button { button, .. } = &b.target {
                        Some(buttons::label(d, button))
                    } else {
                        None
                    }
                });
                let show = action.is_some() && q.h >= 38.;
                if show {
                    let line = panel_kit::fit(action.as_deref().unwrap(), (q.w - 8.).max(1.), 11.);
                    c.text(
                        q.center() + p(-panel_kit::width(&line, 11.) * 0.5, q.h * 0.18 - 6.),
                        &line,
                        11.,
                        if pressed { BG } else { MINT },
                    );
                }
                let short = panel_kit::fit(caption, q.w - 4., 14.);
                let size = if q.w > 70. { 14. } else { 12. };
                c.text(
                    q.center()
                        - p(
                            panel_kit::width(&short, size) * 0.5,
                            size * 0.57 + if show { q.h * 0.2 } else { 0. },
                        ),
                    &short,
                    size,
                    if pressed { BG } else { tone },
                );
            } else if cell.control.message == Message::Axis && q.h > 30. && q.w > 20. {
                let rail = q.part(0., 6., q.w, q.h - 29.);
                let x = rail.center().x;
                c.line(p(x, rail.y), p(x, rail.end().y), 4., EDGE);
                c.line(
                    p(x - 9., rail.center().y),
                    p(x + 9., rail.center().y),
                    1.,
                    DIM,
                );
                if let Some(t) = accepted {
                    let y = rail.end().y - t * rail.h;
                    c.line(p(x, y), p(x, rail.end().y), 3., tone);
                    c.fill(rect(x - 10., y - 2., 20., 4.), 2., tone);
                }
                if active && let Some(v) = state.physical {
                    c.dot(p(x, rail.end().y - v as f32 * rail.h), 3., WHITE)
                }
                let text = panel_kit::fit(caption, q.w - 4., 12.);
                c.text(
                    p(x - panel_kit::width(&text, 12.) * 0.5, q.end().y - 15.),
                    text,
                    12.,
                    tone,
                );
            } else {
                let center = q.center() - p(0., 6.);
                let radius = (q.w.min(q.h - 16.) * 0.41).clamp(1., 66.);
                if radius > 8. {
                    for i in 0..=12 {
                        let t = i as f32 / 12.;
                        c.line(
                            tip(center, radius + 2., t),
                            tip(center, radius + if i % 3 == 0 { 5. } else { 3. }, t),
                            1.4,
                            if accepted.is_some_and(|x| x >= t) {
                                tone
                            } else {
                                EDGE
                            },
                        )
                    }
                }
                c.dot(center, radius, if active { tone } else { EDGE });
                c.dot(center, (radius - 1.5).max(0.), BASE);
                if let Some(t) = accepted {
                    c.line(center, tip(center, radius, t), 2., tone)
                }
                if active && let Some(v) = state.physical {
                    c.dot(tip(center, radius, v as f32), 2.5, WHITE)
                }
                let h = if q.w > 95. { 12. } else { 10. };
                let mut short = panel_kit::fit(caption, q.w - 3., h);
                if let Some(d) = descriptor {
                    let full = format!("{caption} · {}", d.label);
                    if panel_kit::width(&full, h) < q.w - 3. {
                        short = full
                    }
                }
                c.text(
                    p(
                        q.center().x - panel_kit::width(&short, h) * 0.5,
                        q.end().y - h * 1.18,
                    ),
                    short,
                    h,
                    tone,
                );
            }
            if pinned {
                c.dot(q.at() + p(4., 4.), 2.5, MINT)
            }
            c.pop();

            if active {
                detail = label.clone();
                let physical = state
                    .physical
                    .map_or_else(|| "—".into(), |v| format!("{:.0}%", 100. * v));
                let pickup = if let Err(reason) = &route {
                    reason.as_str()
                } else if outside {
                    "Out of range"
                } else if pad {
                    "Momentary"
                } else if binding.is_none() {
                    "Unassigned"
                } else if descriptor.is_some_and(|d| !d.writable) {
                    "Read only"
                } else {
                    match state.pickup {
                        Some(Effect::Preview(_)) | Some(Effect::Commit(_)) => "Picked up",
                        Some(Effect::Waiting) => "Waiting for pickup",
                        Some(Effect::Unreachable) => "Out of range",
                        _ => "Idle",
                    }
                };
                status = if outside && let (Some(d), Some(b)) = (descriptor, binding) {
                    let [lo, hi] = b.range.unwrap_or([d.min, d.max]);
                    format!("Out of range · set {lo}–{hi} {} in Play", d.unit)
                } else if matches!(state.pickup, Some(Effect::Waiting))
                    && let (Some(target), Some(v)) = (accepted, state.physical)
                {
                    let dir = if target > v as f32 { "up" } else { "down" };
                    format!("Waiting for pickup · slide {dir} to {:.0}%", target * 100.)
                } else if pad {
                    match binding.map(|b| &b.target) {
                        None => "Assign a hold, toggle, step or reset",
                        Some(Target::Button { button, .. })
                            if !matches!(
                                button.action,
                                schema_rs::parameters::ButtonAction::Hold { .. }
                            ) =>
                        {
                            "Tap to apply · Undo to revert"
                        }
                        _ if state.physical.is_some() => "Held · release to restore",
                        _ => "Press and hold · release to restore",
                    }
                    .into()
                } else {
                    if state.physical.is_some() {
                        format!("Virtual {physical} · {pickup}")
                    } else if binding.is_none() {
                        "Tap Assign or drag a parameter here".into()
                    } else {
                        "Swipe vertically through the current value".into()
                    }
                };
            }
            let spoken = if active {
                format!("{label} · {status}")
            } else {
                label
            };
            c.hit(q, format!("instrument:control:{id}"), spoken);
        }
        let footer = area.part(0., height + 40., area.w, 82.);
        if let Some((serial, reference)) = &self.tools.surface.learn
            && *serial == self.serial
            && let Some(d) = items.iter().find(|d| &d.reference == reference)
        {
            c.caption(
                footer.part(0., 0., area.w, 22.),
                &format!("Learn · {}", self.parameter_name(d)),
                13.,
                MINT,
            );
            c.caption(
                footer.part(0., 23., area.w, 20.),
                "Choose a knob or a pad",
                12.,
                WHITE,
            );
            c.btn(
                footer.part(0., 46., area.w, 32.),
                "event:surface:cancel-learn",
                "Cancel Learn",
                false,
            );
            return Ok(());
        }
        if mapping {
            c.caption(
                footer.part(0., 0., area.w, 26.),
                "Drop on a control · move away to cancel",
                13.,
                MINT,
            );
            c.caption(
                footer.part(0., 26., area.w, 23.),
                "Pads · hold, toggle, step or reset",
                12.,
                DIM,
            );
            return Ok(());
        }
        c.caption(footer.part(0., 0., area.w, 20.), &detail, 12., WHITE);
        c.caption(
            footer.part(0., 21., area.w, 20.),
            &status,
            12.,
            if status.starts_with("Out") || status.starts_with("Waiting") {
                GOLD
            } else {
                DIM
            },
        );
        let controls = footer.part(0., 46., footer.w, 34.);
        if !state.control.is_empty()
            && routes.binding(&state.control).is_ok_and(|b| {
                b.is_none_or(|b| matches!(b.target, Target::Public(_) | Target::Button { .. }))
            })
        {
            choice(
                c,
                columns(controls, 0., 0.55),
                "assign",
                &format!("Assign {}", routes.label(&state.control)),
                false,
            )
        }
        if routes.plan().is_some()
            && !state.control.is_empty()
            && routes.binding(&state.control).is_ok_and(|b| b.is_some())
        {
            let pinned = routes.pinned(&state.control);
            choice(
                c,
                columns(controls, 0.55, 0.45),
                "pin",
                if pinned { "Unpin" } else { "Pin across banks" },
                pinned,
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn assignment(id: &str, control: &str) -> Binding {
        Binding {
            id: id.into(),
            source: play::source(&crate::controller_bindings::profile(None).unwrap(), control),
            target: Target::Public(ParameterRef {
                instance: "wash-a".into(),
                parameter: "speed".into(),
            }),
            range: Some([0.1, 0.8]),
            log: Some(true),
        }
    }
    fn assigned_project(list: Vec<Binding>) -> Project {
        let mut project = Project::demo();
        let Command::SetAuthoring { authoring } = bindings::store(&project, list).unwrap() else {
            panic!()
        };
        project.authoring = authoring;
        project
    }
    #[test]
    fn replica_bank_pin_survives_reopen_and_does_not_shadow() {
        let project = assigned_project(vec![
            assignment("speed-a", "K1"),
            assignment("energy", "K2"),
        ]);
        let state = Replica::default();
        let mut routes = Routes::read(&project, &state).unwrap();
        assert_eq!(routes.add_bank().unwrap(), "B");
        let Command::SetAuthoring { authoring } = routes.command(&project).unwrap() else {
            panic!()
        };
        let mut saved = project;
        saved.authoring = authoring;
        let mut routes = Routes::read(&saved, &state).unwrap();
        assert_eq!(routes.binding("K1").unwrap().unwrap().id, "speed-a");
        routes.toggle_pin("K1").unwrap();
        let Command::SetAuthoring { authoring } = routes.command(&saved).unwrap() else {
            panic!()
        };
        saved.authoring = authoring;
        let other = Replica {
            bank: Some("B".into()),
            selected: None,
        };
        let reopened = Routes::read(&saved, &other).unwrap();
        assert_eq!(reopened.binding("K1").unwrap().unwrap().id, "speed-a");
        assert!(reopened.binding("K2").unwrap().is_none());
        assert!(reopened.pinned("K1"));
        let mut conflict = Routes::read(&saved, &state).unwrap();
        conflict
            .plans
            .devices
            .get_mut(&*conflict.profile.id)
            .unwrap()
            .banks[1]
            .controls
            .insert("K2".into(), Assignment::Fixed("other".into()));
        assert!(conflict.toggle_pin("K2").is_err());
    }
    #[test]
    fn replica_no_implicit_choice_for_ambiguous_assignments() {
        let project = assigned_project(vec![assignment("a", "K1"), assignment("b", "K1")]);
        let mut routes = Routes::read(&project, &Replica::default()).unwrap();
        assert!(routes.binding("K1").is_err());
        assert!(routes.add_bank().is_err());
    }
    #[test]
    fn replica_marker_uses_knob_range_without_clamping_external_values() {
        let binding = assignment("speed", "K1");
        let mut d = Descriptor {
            kind: "float".into(),
            options: vec![],
            typed_value: None,
            typed_default: json!(0.25),
            reference: ParameterRef {
                instance: "wash-a".into(),
                parameter: "speed".into(),
            },
            label: "Breathing speed".into(),
            unit: "Hz".into(),
            min: 0.01,
            max: 2.,
            default: 0.25,
            curve: schema_rs::parameters::Curve::Log,
            value: Some(0.08_f64.sqrt()),
            writable: true,
            reason: None,
            fixture: "fixture-1".into(),
            layer: 0,
            owner: 1,
            node: Some(4),
            key: "Period".into(),
            order: 0,
        };
        assert_eq!(marker(&d, &binding), Some(0.5));
        d.value = Some(1.2);
        assert_eq!(marker(&d, &binding), None);
        assert_eq!(d.value, Some(1.2));
    }
    #[test]
    fn replica_selected_route_uses_explicit_instance_only() {
        let mut one = assignment("a", "K1");
        let mut two = assignment("b", "K1");
        if let Target::Public(r) = &mut one.target {
            r.instance = "one".into()
        }
        if let Target::Public(r) = &mut two.target {
            r.instance = "two".into()
        }
        let mut project = assigned_project(vec![one, two]);
        project.authoring.as_mut().unwrap().extra.insert("instrument_banks".into(),json!({"version":1,"devices":{"mpd218":{"pins":{},"banks":[{"id":"A","controls":{"K1":{"selected":{"one":"a","two":"b"}}}}]}}}));
        let mut state = Replica::default();
        assert!(
            Routes::read(&project, &state)
                .unwrap()
                .binding("K1")
                .unwrap()
                .is_none()
        );
        state.selected = Some("two".into());
        assert_eq!(
            Routes::read(&project, &state)
                .unwrap()
                .binding("K1")
                .unwrap()
                .unwrap()
                .id,
            "b"
        );
        let mut stale = Routes::read(&project, &state).unwrap();
        stale.list[1].target = stale.list[0].target.clone();
        assert!(stale.binding("K1").is_err());
    }
}
