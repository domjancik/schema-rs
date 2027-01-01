use super::*;
use schema_rs::{
    bindings::{self, Binding, Effect, Gesture, Live, Source, Target},
    parameters::ParameterRef,
};

#[derive(Default)]
pub(super) struct Pointer {
    gain: Option<ParameterRef>,
    definition: Option<surface::Shared>,
    serial: u64,
    consumed: bool,
    device: String,
    packet: Option<(String, f64, f32)>,
    pending: Option<f64>,
    pub control: String,
    pub physical: Option<f64>,
    pub pickup: Option<Effect>,
    held: bool,
    pub(super) widget_button: Option<u64>,
    knob: Option<(Binding, bindings::Drag, bindings::Response, f64)>,
}

pub(super) fn source(profile: &bindings::Profile, id: &str) -> Source {
    Source {
        device: profile.id.to_string(),
        control: id.into(),
    }
}

pub(super) fn position(r: Box2, q: P) -> [f64; 2] {
    let t = ((q - r.at()) / r.size()).clamp(P::ZERO, P::ONE);
    [t.x as f64, 1. - t.y as f64]
}

impl Studio {
    fn replica_packet(&mut self, phase: &str, value: f64) {
        let surface = &mut self.tools.surface;
        let state = &mut surface.pointer;
        let Some((binding, last, sent)) = &mut state.packet else {
            return;
        };
        if phase == "update" && self.time - *sent < 0.016 {
            state.pending = Some(value);
            return;
        }
        state.pending = None;
        *last = value;
        *sent = self.time;
        let msg = json!({"action":"replica","device":state.device,"phase":phase,"binding":binding,"value":value,
            "bank":surface.replica.bank,"instance":surface.replica.selected,"control":state.control});
        if phase == "end" || phase == "cancel" {
            state.packet = None;
        }
        self.link.send(Job {
            ack: self.synced,
            serial: self.serial,
            watch: self.doc.watch(),
            views: self.view_sources(),
            paused: self.paused,
            black: self.black,
            debug: self.debug,
            performance: vec![msg],
            ..Job::default()
        })
    }
    pub(crate) fn replica_heartbeat(&mut self) {
        let state = &self.tools.surface.pointer;
        if state.widget_button.is_some() && (self.drag.is_none() || state.serial != self.serial) {
            self.cancel_instrument();
            return;
        }
        if let Some((_, last, sent)) = &state.packet {
            if self.drag.is_none() || state.serial != self.serial {
                self.cancel_instrument()
            } else if !state.held && (state.pending.is_some() || self.time - *sent >= 0.5) {
                self.replica_packet("update", state.pending.unwrap_or(*last))
            }
        }
    }
    pub(crate) fn cancel_instrument(&mut self) {
        self.tools.surface.pointer.definition = None;
        self.restore_control_sample();
        self.tools.surface.pointer.gain = None;
        if let Some(id) = self.tools.surface.pointer.widget_button.take() {
            self.send_surface_button(id, false);
        }
        self.cancel_play();
        self.replica_packet("cancel", 0.);
        let state = &mut self.tools.surface.pointer;
        state.knob = None;
        state.pickup = None;
        state.physical = None;
        state.held = false;
    }

    pub(crate) fn start_instrument(&mut self, key: &str, r: Box2, q: P) -> Result<(), String> {
        self.cancel_instrument();
        self.tools.surface.pointer.consumed = false;
        self.tools.surface.pointer.serial = self.serial;
        if let Some(id) = key.strip_prefix("instrument:widget:") {
            let stack = self.surface_stack()?.ok_or("Surface closed")?;
            let node = stack
                .root
                .find(id.parse().map_err(|_| "Invalid widget")?)
                .ok_or("Missing widget")?;
            if node.behavior == "Slider"
                && gain_ref(node).is_none()
                && values::spec(node, &catalogue(&self.doc.project)).is_some()
            {
                self.check_controller_edit()?;
                return Ok(());
            }
            if let Ok(spec) = surface::Shared::from_node(node)
                && spec.definition.is_some()
            {
                self.check_controller_edit()?;
                self.doc.definition_owners(&spec)?;
                self.tools.surface.pointer.definition = Some(spec);
                return Ok(());
            }
            if let Some(reference) = gain_ref(node) {
                self.check_controller_edit()?;
                self.tools.surface.pointer.gain = Some(reference);
                return Ok(());
            }
            if node.behavior == "Button" {
                self.check_controller_edit()?;
                self.tools.surface.pointer.widget_button = Some(node.id);
                self.send_surface_button(node.id, true);
            } else {
                self.play_sample(
                    surface::edit(node, position(r, q), &catalogue(&self.doc.project))?,
                    false,
                )?;
            }
            return Ok(());
        }
        let Some(id) = key.strip_prefix("instrument:control:") else {
            return Ok(());
        };
        if let Some((serial, reference)) = self.tools.surface.learn.clone() {
            if serial != self.serial {
                self.tools.surface.learn = None;
                return Err("Project changed · choose Learn again".into());
            }
            self.replica_assign(id, reference)?;
            self.tools.surface.learn = None;
            self.tools.surface.pointer.consumed = true;
            return Ok(());
        }
        self.tools.surface.pointer.control = id.into();
        let p = self.doc.authored()?;
        let Some(b) = self.replica_binding(id)? else {
            return Ok(());
        };
        if self.preview
            || self.node.previewing()
            || self.desk.open && self.desk.locked && !matches!(b.target, Target::Live(_))
        {
            return Err("Unlock to edit local parameters".into());
        }
        match &b.target {
            Target::Live(Live::Pad { .. }) | Target::Button { .. } => {
                self.tools.surface.pointer.held = true;
                self.tools.surface.pointer.physical = Some(1.);
            }
            Target::Public(_) => {
                let (response, accepted) = b.read(&p)?;
                let mut drag = bindings::Drag::default();
                let effect = drag.step(
                    Gesture::Start {
                        value: position(r, q)[1],
                    },
                    response,
                    accepted,
                )?;
                let state = &mut self.tools.surface.pointer;
                state.physical = drag.physical();
                state.pickup = Some(effect);
                state.knob = Some((b.clone(), drag, response, accepted));
            }
            _ => return Err("Replica supports exposed scalars and live pads".into()),
        }
        let value = self.tools.surface.pointer.physical.unwrap_or_default();
        self.tools.surface.pointer.device = b.source.device;
        self.tools.surface.pointer.packet = Some((b.id, value, self.time));
        self.replica_packet("begin", value);
        Ok(())
    }

    pub(crate) fn move_instrument(&mut self, q: P) {
        let Some(d) = &self.drag else { return };
        if let Some(id) = d.key.strip_prefix("instrument:widget:") {
            if self.tools.surface.stroke.is_some()
                && let Ok(Some(s)) = self.surface_stack()
                && let Some(n) = s.root.find(id.parse().unwrap_or_default())
                && let Ok(c) = surface::edit(n, position(d.r, q), &catalogue(&self.doc.project))
                && let Err(e) = self.play_sample(c, false)
            {
                self.say(e)
            }
            return;
        }
        let state = &mut self.tools.surface.pointer;
        if let Some((_, drag, response, accepted)) = &mut state.knob {
            let value = position(d.r, q)[1];
            state.pickup = drag
                .step(Gesture::Update { value }, *response, *accepted)
                .ok();
            state.physical = drag.physical();
            self.replica_packet("update", value);
        }
    }

    pub(crate) fn release_instrument(&mut self, d: &Drag, q: P) -> Result<(), String> {
        let definition = self.tools.surface.pointer.definition.take();
        self.tools.surface.pointer.gain = None;
        if std::mem::take(&mut self.tools.surface.pointer.consumed) {
            return Ok(());
        }
        if self.tools.surface.pointer.widget_button.is_some() {
            self.cancel_instrument();
            return Ok(());
        }
        if self.tools.surface.pointer.held {
            self.replica_packet("end", 0.);
            self.cancel_instrument();
            return Ok(());
        }
        if self.serial != self.tools.surface.pointer.serial
            || !self.tools.surface.open
            || !self
                .canvas
                .hits
                .iter()
                .any(|h| h.key == d.key && h.pane == d.pane)
        {
            self.cancel_instrument();
            return Err("Surface changed during gesture".into());
        }
        let items = catalogue(&self.doc.project);
        if let Some(id) = d.key.strip_prefix("instrument:widget:") {
            let stack = self.surface_stack()?.ok_or("Surface closed")?;
            let node = stack
                .root
                .find(id.parse().map_err(|_| "Invalid widget")?)
                .ok_or("Missing widget")?;
            if node.behavior == "Button" {
                return Ok(());
            }
            if values::spec(node, &items).is_some() {
                if !d.r.has(q) || d.moved {
                    return Ok(());
                }
                return self.activate_surface_value(node.id);
            }
            if let Some(spec) = definition {
                self.check_controller_edit()?;
                if json!(spec) != node.properties["Shared"] {
                    return Err("Surface changed".into());
                }
                let next = self.doc.adjust_definition(&spec, position(d.r, q)[0])?;
                return self.commit(next, "Adjust stack definition");
            }
            if let Some(reference) = gain_ref(node) {
                return self.commit_gain(&reference, position(d.r, q)[0]);
            }
            let command = surface::edit(node, position(d.r, q), &items)?;

            if self.tools.surface.stroke.is_none() {
                return Ok(());
            }
            return self.play_sample(command, true);
        }
        if let Some(data) = d.key.strip_prefix("instrument:parameter:") {
            let reference: ParameterRef = serde_json::from_str(data).map_err(|e| e.to_string())?;
            let Some(hit) = self.canvas.find(q) else {
                return Ok(());
            };
            let dest = hit.key.clone();
            if dest == d.key && d.moved {
                return Ok(());
            }
            if dest == d.key {
                let label = catalogue(&self.doc.project)
                    .into_iter()
                    .find(|v| v.reference == reference)
                    .ok_or("Missing parameter")?;
                if !label.writable {
                    return Err(label.reason.unwrap_or_else(|| "Read only".into()));
                }
                let token = instruments::token(&reference);
                let mut choices = vec![(
                    format!("instrument:value:{token}"),
                    format!("Edit {}", label.label),
                )];
                self.parameter_actions(&label, &mut choices);
                if self.tools.surface.page == 1 {
                    choices.push((
                        format!("event:surface:learn:{}", json!(reference)),
                        "Learn next control…".into(),
                    ));
                    choices.extend(self.control_choices(&reference)?);
                } else if let Some(stack) = self.surface_stack()? {
                    let mut counts = std::collections::BTreeMap::new();
                    for widget in surface::layout(&stack, [1., 1.], |_| None)? {
                        let node = widget.node;
                        if !values::accepts(node, &label) {
                            continue;
                        }
                        let idx = counts.entry(&node.behavior).or_insert(0);
                        *idx += 1;
                        let keys: &[&str] = if node.behavior == "XY Pad" {
                            &["X", "Y"]
                        } else {
                            &["Target"]
                        };
                        for key in keys {
                            if check_axis(node, key, &reference).is_err() {
                                continue;
                            }
                            let axis = if *key == "Target" { "" } else { key };
                            let context = node
                                .properties
                                .get(*key)
                                .and_then(|v| surface::descriptor(&items, v))
                                .map(|d| self.parameter_context(d))
                                .unwrap_or_default();
                            choices.push((
                                format!(
                                    "event:surface:bind:{}:{key}:{}",
                                    node.id,
                                    json!(reference)
                                ),
                                format!(
                                    "{} {idx} {axis} · {context}",
                                    if node.behavior == "Slider" {
                                        values::label(&label)
                                    } else {
                                        node.behavior.as_str()
                                    }
                                ),
                            ));
                        }
                    }
                }
                choices.push((
                    format!("event:surface:inspect:{token}"),
                    "Open parameter in Inspector".into(),
                ));
                self.menu(choices);
                return Ok(());
            }
            if hit.pane != d.pane {
                return Ok(());
            }
            if !items.iter().any(|x| x.reference == reference && x.writable) {
                return Err("Parameter is read only".into());
            }
            if let Some(id) = dest.strip_prefix("instrument:control:") {
                return self.replica_assign(id, reference);
            }
            if let Some(id) = dest.strip_prefix("instrument:widget:") {
                let mut stack = self.surface_stack()?.ok_or("Surface closed")?;
                let node = stack
                    .root
                    .find_mut(id.parse().map_err(|_| "Invalid widget")?)
                    .ok_or("Missing widget")?;
                let key = if node.behavior == "XY Pad" {
                    assignment_axis(&hit.r, q)
                } else {
                    "Target"
                };
                if node.behavior == "Button" {
                    return self.setup_button(buttons::Destination::Widget(node.id), reference);
                }
                if !items
                    .iter()
                    .any(|d| d.reference == reference && values::accepts(node, d))
                {
                    return Err("Use a button for this parameter".into());
                }
                check_axis(node, key, &reference)?;
                if node.properties.get(key) == Some(&json!(reference)) {
                    return Ok(());
                }
                bind(node, key, json!(reference));
                return self.save_surface(stack);
            }
            return Ok(());
        }
        if self.tools.surface.pointer.knob.take().is_some() {
            // Flush the final coordinate before ending, even inside the throttle window.
            if let Some(packet) = &mut self.tools.surface.pointer.packet {
                packet.2 = -1.;
            }
            self.replica_packet("update", position(d.r, q)[1]);
            self.replica_packet("end", 0.);
        }
        Ok(())
    }
}

fn gain_ref(node: &Node) -> Option<ParameterRef> {
    if node.behavior != "Slider" {
        return None;
    }
    let target: ParameterRef =
        serde_json::from_value(node.properties.get("Target")?.clone()).ok()?;
    surface::gains::is_gain(&target).then_some(target)
}

impl Studio {
    pub(crate) fn surface_gain_position(&self) -> Option<f64> {
        let state = &self.tools.surface.pointer;
        if state.gain.is_none() && state.definition.is_none() {
            return None;
        }
        let d = self.drag.as_ref()?;
        (state.serial == self.serial && d.key.starts_with("instrument:widget:"))
            .then(|| position(d.r, self.at)[0])
    }
    pub(super) fn preview_gain_level(&self, items: &mut [schema_rs::parameters::Descriptor]) {
        if let Some(value) = self.surface_gain_position()
            && let Some(reference) = &self.tools.surface.pointer.gain
            && let Some(d) = items.iter_mut().find(|d| d.reference == *reference)
        {
            d.value = Some(value);
            d.typed_value = Some(json!(value));
        }
    }
    pub(crate) fn gain_sample_doc(&self, value: f64) -> Result<Doc, String> {
        self.check_controller_edit()?;
        if self.desk.play_requested
            || self.rig.performance["show"]["active"] == true
            || self.live_armed()
            || self.output_state().busy()
            || self.doc.project.output.enabled
            || self.node.connected_or_connecting()
            || self.rig.remote_preview
            || self.stagehand_preview_doc().is_some()
        {
            return Err("Preview gains in local capture only".into());
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.sharing.busy() {
            return Err("Local preview only".into());
        }
        if let Some(spec) = &self.tools.surface.pointer.definition {
            return self.doc.adjust_definition(spec, value);
        }
        let target = self
            .tools
            .surface
            .pointer
            .gain
            .as_ref()
            .ok_or("Gain unavailable")?;
        let command = surface::gains::command(&self.doc.authored()?, target, value)?;
        let mut doc = self.doc.clone();
        let mut host = schema_rs::runtime::EngineSession::new(doc.project)?;
        host.command(command, Some(0))?;
        doc.project = host.publication().project;
        Ok(doc)
    }

    pub(super) fn commit_gain(
        &mut self,
        reference: &ParameterRef,
        value: f64,
    ) -> Result<(), String> {
        self.check_controller_edit()?;
        if self.desk.play_requested || self.rig.performance["show"]["active"] == true {
            return Err("Release playback before editing brightness.".into());
        }
        let command = surface::gains::command(&self.doc.authored()?, reference, value)?;
        self.command_edit(self.doc.clone(), "Brightness", command)
    }
}

pub(super) fn check_axis(node: &Node, key: &str, reference: &ParameterRef) -> Result<(), String> {
    if node.behavior == "XY Pad" {
        let other = if key == "X" { "Y" } else { "X" };
        if node.properties.get(other) == Some(&json!(reference)) {
            return Err(format!("Already on {other} · choose another parameter"));
        }
    }
    Ok(())
}
fn assignment_axis(r: &Box2, at: P) -> &'static str {
    if at.x < r.center().x { "X" } else { "Y" }
}

impl Studio {
    // Use the same clipped, frontmost hit and axis split as release. This
    // overlay draws no hits, so it cannot intercept a drop or change selection.
    pub(crate) fn paint_assignment(&self, c: &mut Canvas, d: &Drag) {
        let Some(data) = d.key.strip_prefix("instrument:parameter:") else {
            return;
        };
        let Ok(reference) = serde_json::from_str::<ParameterRef>(data) else {
            return;
        };
        let Some(source) = catalogue(&self.doc.project)
            .into_iter()
            .find(|x| x.reference == reference)
        else {
            return;
        };
        let hover = c.find(self.at).filter(|h| h.pane == d.pane).cloned();
        let mut hint = if self.tools.surface.page == 1 {
            "Drop on a continuous control"
        } else {
            "Drop on a control"
        }
        .to_string();
        let mut tone = BLUE;
        if !source.writable {
            hint = "Read only".into();
            tone = GOLD;
        } else if let Some(h) = hover {
            let mut target = h.r;
            if let Some(id) = h.key.strip_prefix("instrument:control:") {
                match self.control_destination(id, &reference) {
                    Ok((occupied, caption)) => {
                        tone = MINT;
                        hint = format!(
                            "{} {caption}",
                            if occupied {
                                "Replace assignment on"
                            } else {
                                "Assign to"
                            }
                        );
                    }
                    Err(e) => {
                        tone = GOLD;
                        hint = e;
                    }
                }
            } else if let Some(id) = h.key.strip_prefix("instrument:widget:")
                && let Ok(Some(stack)) = self.surface_stack()
                && let Some(node) = stack.root.find(id.parse().unwrap_or_default())
            {
                tone = MINT;
                hint = if !values::accepts(node, &source) {
                    tone = GOLD;
                    "Use a button for this parameter".into()
                } else if node.behavior == "XY Pad" {
                    let axis = assignment_axis(&h.r, self.at);
                    target.w *= 0.5;
                    if axis == "Y" {
                        target.x += target.w;
                    }
                    if let Err(reason) = check_axis(node, axis, &reference) {
                        tone = GOLD;
                        reason
                    } else {
                        format!("Assign to {axis} axis")
                    }
                } else {
                    format!("Assign to {}", node.behavior)
                };
            }
            if tone != BLUE {
                let a = target.at();
                let b = target.end();
                let x = p(b.x, a.y);
                let y = p(a.x, b.y);
                for (u, v) in [(a, x), (x, b), (b, y), (y, a)] {
                    c.line(u, v, 2.5, tone)
                }
            }
        }
        let w = (self.size.x - 16.).clamp(100., 275.);
        let x = (self.at.x - w * 0.5).clamp(8., (self.size.x - w - 8.).max(8.));
        let y = if self.at.y < 112. {
            self.at.y + 38.
        } else {
            self.at.y - 106.
        };
        let card = rect(x, y, w, 56.);
        c.outline(card, 8., BASE, tone);
        c.icon(card.at() + p(10., 10.), "sliders-horizontal", 16., tone);
        c.caption(
            card.part(34., 5., w - 40., 21.),
            &self.parameter_name(&source),
            12.,
            WHITE,
        );
        c.caption(card.part(12., 27., w - 24., 22.), &hint, 12., tone);
        c.dot(self.at, 4., tone);
    }
}
