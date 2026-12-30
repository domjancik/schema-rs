use crate::*;
use schema_rs::parameters::{self, Descriptor, ParameterEdit, ParameterRef};
mod destinations;
mod ranges;
pub(crate) use destinations::ParameterDestination;
pub(crate) mod typed;

#[cfg(test)]
impl Studio {
    pub(crate) fn wait_for_parameter(&mut self, count: usize) {
        for _ in 0..150 {
            if let Some(r) = self.link.poll() {
                self.ingest(r);
            }
            if self.undo.len() > count {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!(
            "Parameter acknowledgement timed out: {} / {:?} serial {} vs {}",
            self.rig.message, self.rig.parameters, self.serial, self.rig.revision
        );
    }
}
#[cfg(test)]
#[test]
fn nested_lfo_inspector_round_trip() {
    let mut s = Studio::new();
    s.doc.switch("fixture-1".into(), 0);
    assert!(!s.doc.project.output.enabled);
    let root = &s.doc.stack().unwrap().root;
    let oscillator = &root.drivers["Value"].children[0].children[0].children[0];
    assert_eq!(oscillator.behavior, "Create.Value.LFO");
    let initial = oscillator.properties["Period"].as_f64().unwrap().recip();
    let id = oscillator.id;
    let owner = root.id;
    s.doc.navigate(id);
    let hits = |s: &Studio| {
        let mut c = Canvas::default();
        s.inspector_panel(&mut c, 0, rect(0., 0., 460., 1200.), "Inspector", 0.);
        c.hits.into_iter().map(|h| h.key).collect::<Vec<_>>()
    };
    assert!(hits(&s).contains(&"instrument:expose:Period".into()));
    s.action("instrument:expose:Period");
    assert_eq!(s.doc.selection, id);
    assert!(!hits(&s).contains(&"instrument:expose:Period".into()));
    let field = hits(&s)
        .into_iter()
        .find_map(|k| k.strip_prefix("slider:public:").map(String::from))
        .unwrap();
    let key = format!("public:{field}");
    assert!(s.logarithmic_field(&key));
    assert_eq!(s.range(&key, initial), [0.01, 2.0]);
    let mut canvas = Canvas::default();
    s.inspector_panel(&mut canvas, 0, rect(0., 0., 460., 1200.), "Inspector", 0.);
    let hit = canvas
        .hits
        .into_iter()
        .find(|h| h.key == format!("slider:{key}"))
        .unwrap();
    let start = hit.r.at() + p(10., 10.);
    let end = start + p(hit.r.w * 0.125, 0.);
    let count = s.undo.len();
    s.down_hit(start, false, hit.clone());
    s.motion(end);
    assert_eq!(s.undo.len(), count);
    s.abort_drag();
    assert_eq!(s.read(&key), json!(initial));
    s.down_hit(start, false, hit);
    s.motion(start + p(8., 0.));
    s.up(end);
    s.wait_for_parameter(count);
    assert_eq!(s.undo.len(), count + 1);
    let accepted = s.read(&key).as_f64().unwrap();
    assert!((accepted - initial * 200_f64.powf(0.125)).abs() < 1e-8);
    s.write(&key, json!(1.2)).unwrap();
    s.action(&format!("instrument:source:{field}"));
    assert_eq!(s.doc.selection, id);
    assert_eq!(s.read("prop:Period"), json!(1. / 1.2));
    s.write("prop:Period", json!(2.)).unwrap();
    s.action(&format!("instrument:owner:{field}"));
    assert_eq!(s.doc.selection, owner);
    assert_eq!(s.read(&key), json!(0.5));
    s.write(&format!("publiclabel:{field}"), json!("Pulse"))
        .unwrap();
    assert_eq!(s.public_descriptor(&field).unwrap().label, "Pulse");
    s.history_step(false);
    assert_eq!(
        s.public_descriptor(&field).unwrap().label,
        "Breathing speed"
    );
    let original = s.doc.stack().unwrap().clone();
    let index = s.library.len();
    s.library.push(original);
    s.doc.switch("fixture-1".into(), 1);
    s.action(&format!("apply:{index}"));
    let copy = s.inspected_parameters().remove(0);
    assert_ne!(token(&copy.reference), field);
    s.write(&format!("public:{}", token(&copy.reference)), json!(1.0))
        .unwrap();
    s.doc.switch("fixture-1".into(), 0);
    assert_eq!(s.read(&key), json!(0.5));
}

pub(crate) fn token(r: &ParameterRef) -> String {
    format!("{}:{}", r.instance, r.parameter)
}

impl Studio {
    pub(crate) fn logarithmic_field(&self, key: &str) -> bool {
        key.strip_prefix("public:")
            .and_then(|id| self.public_descriptor(id))
            .is_some_and(|d| d.curve == parameters::Curve::Log)
    }
    pub(crate) fn inspected_parameters(&self) -> Vec<Descriptor> {
        let mut items: Vec<Descriptor> = self
            .doc
            .stack()
            .map(|stack| parameters::stack_catalogue(&self.doc.fixture, self.doc.layer, stack))
            .unwrap_or_default();
        self.overlay_parameters(&mut items);
        items
    }
    pub(crate) fn overlay_parameters(&self, items: &mut [Descriptor]) {
        if self.rig.revision == self.serial {
            for item in items {
                if let Some(d) = self
                    .rig
                    .parameters
                    .iter()
                    .find(|d| d.reference == item.reference)
                {
                    item.value = d.value;
                    item.typed_value = d.typed_value.clone();
                }
            }
        }
    }
    pub(crate) fn public_descriptor(&self, key: &str) -> Option<Descriptor> {
        self.inspected_parameters()
            .into_iter()
            .find(|d| token(&d.reference) == key)
            .or_else(|| {
                let mut d = parameters::catalogue(&self.doc.project)
                    .into_iter()
                    .find(|d| token(&d.reference) == key)?;
                self.overlay_parameters(std::slice::from_mut(&mut d));
                Some(d)
            })
    }
    fn parameter_command(&mut self, edit: ParameterEdit) -> Result<(), String> {
        self.command_edit(
            self.doc.clone(),
            "Instrument parameter",
            schema_rs::engine::Command::Parameter { edit },
        )
    }
    pub(crate) fn write_public(&mut self, op: &str, key: &str, value: Value) -> Result<(), String> {
        let reference = self
            .public_descriptor(key)
            .ok_or("Parameter unavailable")?
            .reference;
        self.parameter_command(if op == "publiclabel" {
            ParameterEdit::Rename {
                reference,
                label: value.as_str().ok_or("Enter a label")?.into(),
            }
        } else {
            ParameterEdit::Set {
                reference,
                value: value.as_f64().ok_or("Enter a number")?,
            }
        })
    }
    // Keep the Inspector, inline editor and performance surface on one set of actions.
    pub(crate) fn parameter_actions(&self, d: &Descriptor, rows: &mut Vec<(String, String)>) {
        if !d.writable {
            return;
        }
        let reference = &d.reference;
        rows.push((
            format!("event:surface:button:new:{}", json!(reference)),
            "Add surface button…".into(),
        ));
        if crate::surface::buttons::editable(d) {
            rows.push((
                format!("event:surface:button:pair:{}", json!(reference)),
                "Add − / + buttons…".into(),
            ));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if parameters::remote_writable(&self.doc.project, d) {
            rows.push((
                format!("share:restricted:target:{}", token(reference)),
                "Grant one control…".into(),
            ));
        }
    }
    pub(crate) fn instrument_action(&mut self, action: &str) -> Result<(), String> {
        if let Some(encoded) = action.strip_prefix("reveal:") {
            let (reference, destination) =
                serde_json::from_str::<(ParameterRef, ParameterDestination)>(encoded)
                    .map_err(|_| "Invalid parameter destination")?;
            return self.reveal_parameter(&reference, destination);
        }
        if action == "surface" || action == "controller" {
            self.tools.surface.open = true;
            self.tools.surface.page = usize::from(action == "controller");
            self.action("open:Event input");
            return Ok(());
        }
        if let Some(key) = action.strip_prefix("expose:") {
            let n = self.doc.node().ok_or("Select a block")?;
            if self.exposed_instrument(n, key).is_some() {
                return Err("Parameter already exposed".into());
            }
            let definition = self
                .exposure_definition(n, key)
                .ok_or("Parameter cannot be exposed")?;
            let root = &self.doc.stack().ok_or("Choose a stack")?.root;
            let owner = root.id;
            let instance = match root.instrument.as_ref().and_then(|i| i.parameters.first()) {
                Some(e) => e.reference.instance.clone(),
                None => storage::new_id()?,
            };
            let reference = ParameterRef {
                instance,
                parameter: storage::new_id()?,
            };
            let fixture = self.doc.fixture.clone();
            let layer = self.doc.layer;
            let node = n.id;
            let command = Command::Parameter {
                edit: ParameterEdit::Expose {
                    reference,
                    fixture,
                    layer,
                    owner,
                    node,
                    definition,
                },
            };
            return self.command_edit(self.doc.clone(), "Exposed instrument parameter", command);
        }
        let (op, key) = action.split_once(':').ok_or("Choose a parameter")?;
        if matches!(op, "value" | "option" | "axis") {
            return self.typed_action(op, key);
        }
        let d = self.public_descriptor(key).ok_or("Parameter unavailable")?;
        let reference = d.reference.clone();
        match op {
            "source" | "owner" => {
                self.focus_parameter_node(&d, op == "owner")?;
            }
            "menu" => {
                let mut rows = vec![(
                    format!("field:publiclabel:{key}"),
                    "Rename parameter".into(),
                )];
                if d.node.is_some() && d.node != Some(self.doc.selection) {
                    rows.push((
                        format!("instrument:source:{key}"),
                        format!("Open source · {}", d.key),
                    ));
                }
                if d.owner != self.doc.selection {
                    rows.push((format!("instrument:owner:{key}"), "Open owner Block".into()));
                }
                rows.push((
                    "instrument:controller".into(),
                    "Open controller mapping".into(),
                ));
                rows.push((format!("binding:menu:{key}"), "Controller bindings…".into()));
                self.parameter_destinations(&d, &mut rows);
                self.parameter_actions(&d, &mut rows);
                if d.order > 0 {
                    rows.push((format!("instrument:first:{key}"), "Move to top".into()))
                }
                rows.push((format!("instrument:remove:{key}"), "Unexpose".into()));
                self.menu(rows)
            }
            "first" => {
                return self.parameter_command(ParameterEdit::Reorder {
                    reference,
                    order: 0,
                });
            }
            "remove" => return self.parameter_command(ParameterEdit::Unexpose { reference }),
            "repair" => {
                return self.parameter_command(ParameterEdit::Repair {
                    reference,
                    node: self.doc.selection,
                });
            }
            _ => return Err("Unknown instrument action".into()),
        }
        Ok(())
    }
    fn exposure_definition(&self, n: &Node, key: &str) -> Option<parameters::Definition> {
        if self.doc.fixture == DIR || n.drivers.contains_key(key) {
            return None;
        }
        parameters::suggest_definition(n, key)
    }

    fn exposed_instrument(&self, n: &Node, key: &str) -> Option<Descriptor> {
        if n.instrument.as_ref()?.anchors.is_empty() {
            return None;
        }
        self.inspected_parameters()
            .into_iter()
            .find(|d| d.node == Some(n.id) && d.key == key)
    }

    pub(crate) fn instrument_button(
        &self,
        c: &mut Canvas,
        r: Box2,
        n: &Node,
        key: &str,
        inline: bool,
    ) -> bool {
        if self.doc.fixture == DIR || n.drivers.contains_key(key) {
            return false;
        }
        let prefix = if inline {
            format!("inline:{}:", n.id)
        } else {
            String::new()
        };
        let (action, label, tip, tone) = if let Some(d) = self.exposed_instrument(n, key) {
            (
                format!("menu:{}", token(&d.reference)),
                "Exposed",
                format!("Manage exposed parameter · {}", display_name(&d)),
                MINT,
            )
        } else if let Some(def) = self.exposure_definition(n, key) {
            let name = if matches!(def.target, parameters::Target::LfoFrequency) {
                "frequency in Hz"
            } else {
                key.trim_start_matches("param.")
            };
            (
                format!("expose:{key}"),
                "Expose",
                format!("Expose {name} on the instrument"),
                WHITE,
            )
        } else {
            return false;
        };
        let prev = c.hits.len();
        c.action(
            r,
            format!("{prefix}instrument:{action}"),
            "sliders-horizontal",
            label,
            tone,
        );
        if let Some(hit) = c.hits.get_mut(prev) {
            hit.label = tip.clone();
        }
        if r.has(c.at) {
            c.port_hint = Some(tip)
        }
        true
    }

    pub(crate) fn instrument_rows(
        &self,
        c: &mut Canvas,
        n: &Node,
        next: &mut impl FnMut(f32) -> Box2,
    ) {
        let lfo = n.behavior == "Create.Value.LFO";
        if self.doc.fixture == DIR {
            return;
        }
        self.vector_rows(c, n, next);
        let rows = self.inspected_parameters();
        if lfo {
            for d in rows
                .iter()
                .filter(|d| d.node.is_none() && d.key == "Period" && d.unit == "Hz")
            {
                let r = next(35.);
                c.action(
                    r.part(0., 0., r.w, 29.),
                    format!("instrument:repair:{}", token(&d.reference)),
                    "cable",
                    &format!("Reconnect {}", d.label),
                    GOLD,
                );
            }
            if n.drivers.contains_key("Period") {
                c.caption(
                    next(28.),
                    "Driven period · frequency is read only",
                    12.,
                    GOLD,
                );
            }
        }
        let mut controls = rows.iter().filter(|d| belongs_to(n, d)).peekable();
        if controls.peek().is_none() {
            return;
        }
        let head = next(36.);
        let w = if head.w >= 246. { 102. } else { 30. };
        c.section(
            head.part(0., 0., head.w - w - 6., 28.),
            "sliders-horizontal",
            "Exposed",
            "",
        );
        c.action(
            head.part(head.w - w, 0., w, 28.),
            "instrument:surface",
            "paddles",
            "Surface",
            MINT,
        );
        for d in controls {
            let key = token(&d.reference);
            let label = display_name(d);
            let r = next(if typed::numeric(d) || d.reason.is_some() {
                54.
            } else {
                34.
            });
            if let Some(reason) = &d.reason {
                c.caption(r.part(0., 0., r.w - 35., 24.), &label, 13., WHITE);
                c.caption(r.part(0., 25., r.w, 22.), reason, 12., GOLD);
            } else if !typed::numeric(d) {
                self.typed_parameter_cell(c, r.part(0., 0., r.w - 33., 27.), d, None);
            } else {
                self.value_row(c, r, &format!("public:{key}"), &label, json!(d.value));
            }
            c.action(
                r.part(r.w - 28., 0., 28., 27.),
                format!("instrument:menu:{key}"),
                "ellipsis",
                "Parameter actions",
                WHITE,
            );
        }
        let line = next(9.);
        c.line(line.at(), line.at() + p(line.w, 0.), 1., EDGE);
    }
}

pub(crate) fn display_name(d: &Descriptor) -> String {
    if d.unit.is_empty() {
        d.label.clone()
    } else {
        format!("{} · {}", d.label, d.unit)
    }
}
pub(crate) fn belongs_to(n: &Node, d: &Descriptor) -> bool {
    d.owner == n.id || d.node == Some(n.id) || n.drivers.values().any(|driver| d.owner == driver.id)
}
