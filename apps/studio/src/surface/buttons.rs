//! Shared authoring flow for a virtual Note and a surface Button.
//! Runtime value calculation and bounds are owned by schema-rs.
use super::*;
use instruments::typed;
use schema_rs::parameters::{
    Button, ButtonAction as Act, Descriptor, ParameterRef, button_actions, button_value,
};

#[derive(Clone)]
pub(super) enum Destination {
    Pad(String),
    Widget(u64),
    Add,
    Pair,
}
#[derive(Clone)]
pub(super) struct Setup {
    dest: Destination,
    serial: u64,
    reference: ParameterRef,
    component: Option<usize>,
    first: Option<Value>,
}
fn key(s: &str) -> String {
    format!("event:surface:button:{s}")
}
pub(super) fn label(d: &Descriptor, button: &Button) -> String {
    let axis = button
        .component
        .map(|i| format!("{} · ", typed::axis(d, i)))
        .unwrap_or_default();
    let text = |v: &Value| typed::display(d, v);
    let action = match &button.action {
        Act::Reset => "Reset".into(),
        Act::Step { delta } => format!(
            "{} {}",
            if *delta > 0. { "+" } else { "−" },
            block::compact_number(delta.abs())
        ),
        Act::Cycle if d.kind == "bool" => "Toggle".into(),
        Act::Cycle => "Cycle".into(),
        Act::Hold { value } => format!("Hold {}", text(value)),
        Act::Set { value } => format!("Set {}", text(value)),
        Act::Toggle { a, b } => format!("{} ↔ {}", text(a), text(b)),
    };
    format!("{axis}{action}")
}
fn part(d: &Descriptor, axis: Option<usize>) -> Value {
    let current = typed::current(d);
    match axis {
        None => current,
        Some(i) if d.kind == "color" => current
            .as_str()
            .and_then(|s| scenic::color(s).ok())
            .and_then(|a| a.get(i).copied())
            .map(|v| json!(v))
            .unwrap_or(json!(0.)),
        Some(i) => current[i].clone(),
    }
}
pub(crate) fn editable(d: &Descriptor) -> bool {
    button_actions(d, false).contains(&"step") || button_actions(d, true).contains(&"step")
}
impl Studio {
    fn draft_button(&self) -> Result<(Setup, Descriptor), String> {
        let setup = self
            .tools
            .surface
            .setup
            .clone()
            .filter(|s| s.serial == self.serial)
            .ok_or("Project changed · assign again")?;
        let d = catalogue(&self.doc.project)
            .into_iter()
            .find(|d| d.writable && d.reference == setup.reference)
            .ok_or("Target unavailable")?;
        Ok((setup, d))
    }
    pub(super) fn setup_button(
        &mut self,
        dest: Destination,
        reference: ParameterRef,
    ) -> Result<(), String> {
        self.check_controller_edit()?;
        self.cancel_instrument();
        self.tools.surface.learn = None;
        self.tools.surface.setup = Some(Setup {
            serial: self.serial,
            dest,
            reference,
            component: None,
            first: None,
        });
        self.button_action("choose")
    }
    pub(super) fn button_action(&mut self, op: &str) -> Result<(), String> {
        if let Some(id) = op.strip_prefix("change:") {
            let s = self.surface_stack()?.ok_or("No surface")?;
            let n = s
                .root
                .find(id.parse().map_err(|_| "Choose a button")?)
                .ok_or("Missing button")?;
            let d = surface::descriptor(&catalogue(&self.doc.project), &n.properties["Target"])
                .map(|d| d.reference.clone())
                .ok_or("Choose a target")?;
            return self.setup_button(Destination::Widget(n.id), d);
        }
        if matches!(op, "new" | "pair") {
            let rows = catalogue(&self.doc.project)
                .iter()
                .filter(|d| d.writable && (op == "new" || editable(d)))
                .map(|d| {
                    (
                        key(&format!("{op}:{}", json!(d.reference))),
                        self.parameter_name(d),
                    )
                })
                .collect::<Vec<_>>();
            if rows.is_empty() {
                return Err("Expose a compatible parameter first".into());
            }
            self.menu(rows);
            return Ok(());
        }
        if let Some((kind, data)) = op.split_once(':')
            && matches!(kind, "new" | "pair")
        {
            let reference = serde_json::from_str(data).map_err(|_| "Invalid parameter")?;
            return self.setup_button(
                if kind == "pair" {
                    Destination::Pair
                } else {
                    Destination::Add
                },
                reference,
            );
        }
        let (mut draft, d) = self.draft_button()?;
        if let Some(index) = op.strip_prefix("component:") {
            draft.component = Some(index.parse().map_err(|_| "Choose an axis")?);
            self.tools.surface.setup = Some(draft);
            return self.button_action("choose");
        }
        let actions = button_actions(&d, draft.component.is_some());
        let pair = matches!(draft.dest, Destination::Pair);
        let axes = match d.kind.as_str() {
            "color" => 4,
            "vector" => 3,
            _ => 0,
        };
        match op {
            "choose" if pair && actions.contains(&"step") => return self.prompt_action("pair"),
            "choose" => {
                let mut rows = Vec::new();
                if !pair {
                    for action in actions {
                        match action {
                            "hold" => rows
                                .push((key("hold"), "Hold a value · restore on release…".into())),
                            "toggle" => rows.push((key("a"), "Toggle between two values…".into())),
                            "step" => {
                                rows.push((key("plus"), "Increase by…".into()));
                                rows.push((key("minus"), "Decrease by…".into()));
                            }
                            "cycle" => rows.push((
                                key("cycle"),
                                if d.kind == "bool" {
                                    "Toggle on / off"
                                } else {
                                    "Cycle choices"
                                }
                                .into(),
                            )),
                            "set" => rows.push((key("set"), "Set a value…".into())),
                            "reset" => rows.push((key("reset"), "Reset to default".into())),
                            _ => (),
                        }
                    }
                }
                if draft.component.is_none() && !button_actions(&d, true).is_empty() {
                    for i in 0..axes {
                        rows.push((
                            key(&format!("component:{i}")),
                            format!("{} component…", typed::axis(&d, i)),
                        ));
                    }
                }
                self.menu(rows);
                Ok(())
            }
            "cycle" => self.store_button(Act::Cycle),
            "reset" => self.store_button(Act::Reset),
            "hold" | "set" | "a" | "plus" | "minus" => self.prompt_action(op),
            _ => {
                if let Some((op, x)) = op.split_once(':') {
                    self.button_input(op, x)
                } else {
                    Err("Unknown button action".into())
                }
            }
        }
    }

    fn prompt_action(&mut self, op: &str) -> Result<(), String> {
        let (draft, d) = self.draft_button()?;
        let step = matches!(op, "plus" | "minus" | "pair");
        if d.kind == "enum" {
            self.menu(
                d.options
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        (
                            key(&format!("{op}:{i}")),
                            format!(
                                "{} · {t}",
                                if op == "a" {
                                    "A"
                                } else if op == "b" {
                                    "B"
                                } else {
                                    &d.label
                                }
                            ),
                        )
                    })
                    .collect(),
            );
            return Ok(());
        }
        if d.kind == "bool" {
            self.menu(
                [(true, "On"), (false, "Off")]
                    .into_iter()
                    .map(|(v, t)| (key(&format!("{op}:{v}")), format!("{} · {t}", d.label)))
                    .collect(),
            );
            return Ok(());
        }
        let color = d.kind == "color" && draft.component.is_none();
        let value = if step {
            if d.kind == "integer" {
                json!(1)
            } else {
                json!(0.1)
            }
        } else {
            part(&d, draft.component)
        };
        let kind = match op {
            "a" => "First value",
            "b" => "Second value",
            "hold" => "While held",
            "set" => "Set value",
            _ => "Step size",
        };
        let axis = draft
            .component
            .map(|i| format!(" · {}", typed::axis(&d, i)))
            .unwrap_or_default();
        self.begin(
            &format!("{}:{op}", if color { "buttoncolor" } else { "buttonvalue" }),
            &format!("{kind} · {}{axis}", d.label),
            value
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| value.to_string()),
        );
        Ok(())
    }

    pub(crate) fn button_input(&mut self, op: &str, text: &str) -> Result<(), String> {
        let (mut draft, d) = self.draft_button()?;
        let value = if draft.component.is_none() && matches!(d.kind.as_str(), "color" | "string") {
            json!(text)
        } else {
            serde_json::from_str(text.trim()).map_err(|_| "Enter a valid value")?
        };
        let action = match op {
            "a" => {
                button_value(
                    &d,
                    &Button {
                        action: Act::Set {
                            value: value.clone(),
                        },
                        component: draft.component,
                    },
                )?;
                draft.first = Some(value);
                self.tools.surface.setup = Some(draft);
                return self.prompt_action("b");
            }
            "b" => {
                let a = draft.first.ok_or("Choose the first value")?;
                if a == value || a.as_f64().is_some() && a.as_f64() == value.as_f64() {
                    return Err("Choose two different values".into());
                }
                Act::Toggle { a, b: value }
            }
            "hold" => Act::Hold { value },
            "set" => Act::Set { value },
            "plus" | "minus" | "pair" => {
                let step = value
                    .as_f64()
                    .filter(|x| {
                        x.is_finite() && *x > 0. && (d.kind != "integer" || x.fract() == 0.)
                    })
                    .ok_or("Use a positive step size compatible with this parameter")?;
                Act::Step {
                    delta: if op == "minus" { -step } else { step },
                }
            }
            _ => return Err("Choose a button action".into()),
        };
        self.store_button(action)
    }

    fn store_button(&mut self, action: Act) -> Result<(), String> {
        self.check_controller_edit()?;
        let (draft, d) = self.draft_button()?;
        let button = Button {
            component: draft.component,
            action,
        };
        schema_rs::parameters::validate_button(&self.doc.project, &d.reference, &button)?;
        let bound = |n: &mut Node, b: &Button| {
            bind(n, "Target", json!(d.reference));
            n.properties.insert("Action".into(), json!(b));
        };
        if let Destination::Pad(id) = draft.dest {
            self.assign_control(&id, d.reference, Some(button))?;
        } else {
            let mut s = self
                .surface_stack()?
                .unwrap_or(surface::parse(surface::EXAMPLE)?);
            if self.surface_stack()?.is_none() {
                s.root.children.clear();
            }
            let selected = if let Destination::Widget(id) = draft.dest {
                let n = s
                    .root
                    .find_mut(id)
                    .filter(|n| n.behavior == "Button")
                    .ok_or("Missing button")?;
                bound(n, &button);
                id
            } else {
                let template = surface::parse(surface::EXAMPLE)?;
                let mut next = self.next_surface_id(&s)?;
                let mut n = template
                    .root
                    .find(6)
                    .ok_or("Missing button template")?
                    .clone();
                bound(&mut n, &button);
                if matches!(draft.dest, Destination::Pair) {
                    let Act::Step { delta } = button.action else {
                        return Err("Choose a step size".into());
                    };
                    let minus = Button {
                        action: Act::Step { delta: -delta },
                        component: button.component,
                    };
                    schema_rs::parameters::validate_button(
                        &self.doc.project,
                        &d.reference,
                        &minus,
                    )?;
                    let mut left = n.clone();
                    bound(&mut left, &minus);
                    let mut row = template.root.children[0].clone();
                    row.children = vec![left, n];
                    n = row;
                }
                n.reidentify(&mut next);
                let id = n.id;
                let parent = self
                    .tools
                    .surface
                    .selected
                    .filter(|id| s.root.find(*id).is_some_and(|n| !n.children.is_empty()))
                    .unwrap_or(s.root.id);
                s.root
                    .find_mut(parent)
                    .ok_or("Missing container")?
                    .children
                    .push(n);
                id
            };
            self.save_surface(s)?;
            self.tools.surface.selected = Some(selected);
        }
        self.tools.surface.setup = None;
        Ok(())
    }
}
