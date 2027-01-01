//! A shared control is resolved against every bound public parameter on each edit.
use super::*;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub label: String,
    pub value: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Shared {
    /// Saved stack, definition-relative node path and property.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<[String; 3]>,
    pub name: String,
    pub targets: Vec<ParameterRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub states: Option<[State; 2]>,
}

impl Shared {
    pub fn from_node(n: &Node) -> Result<Self> {
        let spec: Self = serde_json::from_value(
            n.properties
                .get("Shared")
                .ok_or("Missing shared binding")?
                .clone(),
        )
        .map_err(|e| e.to_string())?;
        let good = |s: &str| {
            !s.trim().is_empty() && s.chars().count() <= 60 && !s.chars().any(char::is_control)
        };
        let mut unique = std::collections::BTreeSet::new();
        if n.behavior != "Slider"
            || !(1..=64).contains(&spec.targets.len())
            || !good(&spec.name)
            || spec
                .targets
                .iter()
                .any(|r| !good_id(r) || gains::is_gain(r) || !unique.insert(r))
            || n.properties.get("Target") != Some(&json!(spec.targets[0]))
            || n.drivers
                .get("Level")
                .and_then(|d| d.properties.get("Target"))
                != n.properties.get("Target")
            || spec.states.as_ref().is_some_and(|s| {
                s[0].value == s[1].value
                    || s[0].label == s[1].label
                    || s.iter().any(|v| !good(&v.label) || !v.value.is_finite())
            })
        {
            return Err("Invalid shared slider targets or switch states".into());
        }
        Ok(spec)
    }
    pub fn resolve<'a>(&self, items: &'a [Descriptor]) -> Result<Vec<&'a Descriptor>> {
        let mut unique = std::collections::BTreeSet::new();
        if !(1..=64).contains(&self.targets.len())
            || self
                .targets
                .iter()
                .any(|r| !good_id(r) || gains::is_gain(r) || !unique.insert(r))
        {
            return Err("Choose between one and 64 distinct public parameters".into());
        }
        let rows = self
            .targets
            .iter()
            .map(|r| {
                items
                    .iter()
                    .find(|d| {
                        d.reference == *r
                            && d.writable
                            && match d.kind.as_str() {
                                "integer" | "float" => d.value.is_some(),
                                "bool" | "color" | "enum" => d.typed_value.is_some(),
                                _ => false,
                            }
                    })
                    .ok_or_else(|| "A shared control target is unavailable or read only".to_owned())
            })
            .collect::<Result<Vec<_>>>()?;
        let first = rows.first().ok_or("Missing control target")?;
        for d in &rows {
            if d.kind != first.kind
                || d.options != first.options
                || d.unit != first.unit
                || d.min != first.min
                || d.max != first.max
                || d.curve != first.curve
            {
                return Err(
                    "Choose parameters with compatible kinds, options, units and ranges".into(),
                );
            }
            if self.states.is_some() && !matches!(d.kind.as_str(), "integer" | "float") {
                return Err("Only numeric parameters accept named switch states".into());
            }
            if self.states.as_ref().is_some_and(|s| {
                s.iter().any(|v| {
                    !(d.min..=d.max).contains(&v.value)
                        || d.kind == "integer" && v.value.fract() != 0.
                })
            }) {
                return Err("Switch values must fit each parameter range".into());
            }
        }
        Ok(rows)
    }
    pub fn position(&self, d: &Descriptor) -> Option<f64> {
        if !matches!(d.kind.as_str(), "integer" | "float") {
            return None;
        }
        if let Some(s) = &self.states {
            let v = d.value?;
            return Some(if (v - s[0].value).abs() <= (v - s[1].value).abs() {
                0.
            } else {
                1.
            });
        }
        level(d)
    }
    /// Use the same typed validation as individual parameter buttons.
    /// A saved definition uses this before converting the value on its source.
    pub fn typed_value(&self, value: Value, items: &[Descriptor]) -> Result<Value> {
        use crate::parameters::{button_value, Button, ButtonAction};
        let set = Button {
            component: None,
            action: ButtonAction::Set {
                value: value.clone(),
            },
        };
        for d in self.resolve(items)? {
            if !matches!(d.kind.as_str(), "bool" | "enum" | "color") {
                return Err("Choose a Boolean, enum or color parameter".into());
            }
            button_value(d, &set)?;
        }
        Ok(value)
    }
    pub fn typed_edit(&self, value: Value, items: &[Descriptor]) -> Result<Command> {
        if self.definition.is_some() {
            return Err("Edit this reference through its saved definition".into());
        }
        let value = self.typed_value(value, items)?;
        Ok(Command::Batch {
            commands: self
                .targets
                .iter()
                .map(|r| Command::Parameter {
                    edit: ParameterEdit::SetTyped {
                        reference: r.clone(),
                        value: value.clone(),
                    },
                })
                .collect(),
        })
    }
    pub fn edit(&self, x: f64, items: &[Descriptor]) -> Result<Command> {
        if self.definition.is_some() {
            return Err("Edit this reference through its saved definition".into());
        }
        let value = self.value(x, items)?;
        Ok(Command::Batch {
            commands: self
                .targets
                .iter()
                .map(|r| Command::Parameter {
                    edit: ParameterEdit::Set {
                        reference: r.clone(),
                        value,
                    },
                })
                .collect(),
        })
    }
    pub fn value(&self, x: f64, items: &[Descriptor]) -> Result<f64> {
        if !(0.0..=1.).contains(&x) {
            return Err("Invalid control position".into());
        }
        let rows = self.resolve(items)?;
        let d = rows[0];
        if !matches!(d.kind.as_str(), "integer" | "float") {
            return Err("Use a typed value for this control".into());
        }
        let value = if let Some(states) = &self.states {
            states[usize::from(x >= 0.5)].value
        } else {
            let v = Response {
                range: [d.min, d.max],
                log: d.curve == Curve::Log,
            }
            .map(x)?;
            if d.kind == "integer" {
                v.round()
            } else {
                v
            }
        };
        Ok(value)
    }
}
fn good_id(r: &ParameterRef) -> bool {
    !r.instance.trim().is_empty() && !r.parameter.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::Project,
        parameters::{catalogue, promote, suggest_definition},
        runtime::EngineSession,
        scenic,
    };

    fn setup(behavior: &str, key: &str) -> (Project, Shared) {
        let mut p = Project::demo();
        let mut targets = vec![];
        for i in 1..=5 {
            let root = &mut p.content.get_mut(&format!("fixture-{i}")).unwrap()[0]
                .as_mut()
                .unwrap()
                .root;
            *root = scenic::new_node(behavior, 1).unwrap();
            if behavior == "Create.Color" {
                let mut value = scenic::new_node("Create.Value", 2).unwrap();
                value.properties.insert("Value".into(), json!(0.1));
                root.children.push(value);
            }
            let r = ParameterRef {
                instance: format!("spot-{i}"),
                parameter: "control".into(),
            };
            let def = suggest_definition(root, key).unwrap();
            promote(root, 1, r.clone(), def).unwrap();
            targets.push(r);
        }
        (
            p,
            Shared {
                name: "Five lights".into(),
                states: None,
                definition: None,
                targets,
            },
        )
    }

    #[test]
    fn boolean_is_a_real_toggle_across_five_lights_after_reopen() {
        let (p, spec) = setup("Create.Color", "Dim by incoming value");
        let mut stack = parse(EXAMPLE).unwrap();
        let slider = stack.root.find_mut(4).unwrap();
        let target = json!(spec.targets[0]);
        slider.properties.insert("Target".into(), target.clone());
        slider.properties.insert("Shared".into(), json!(spec));
        slider
            .drivers
            .get_mut("Level")
            .unwrap()
            .properties
            .insert("Target".into(), target);
        let mut p = p;
        p.authoring = Some(store(p.authoring.as_ref(), stack).unwrap());
        let items = catalogue(&p);
        assert!(spec.edit(1., &items).is_err());
        assert!(spec.typed_edit(json!(1), &items).is_err());
        let mut host = EngineSession::new(p).unwrap();
        host.command(spec.typed_edit(json!(true), &items).unwrap(), Some(0))
            .unwrap();
        let reopened: Project =
            serde_json::from_slice(&serde_json::to_vec(host.engine.project()).unwrap()).unwrap();
        let stack = load(reopened.authoring.as_ref()).unwrap().unwrap();
        let spec = Shared::from_node(stack.root.find(4).unwrap()).unwrap();
        let check = |p: &Project, v: bool| {
            let items = catalogue(p);
            let rows = spec.resolve(&items).unwrap();
            assert_eq!(rows.len(), 5);
            assert!(rows
                .iter()
                .all(|d| d.typed_value == Some(json!(v)) && d.value.is_none()));
        };
        check(&reopened, true);
        let mut host = EngineSession::new(reopened).unwrap();
        let cmd = spec
            .typed_edit(json!(false), &catalogue(host.engine.project()))
            .unwrap();
        let rev = host.command(cmd, Some(0)).unwrap();
        check(host.engine.project(), false);
        host.command(Command::Undo, Some(rev)).unwrap();
        check(host.engine.project(), true);
    }

    #[test]
    fn typed_groups_reject_mismatched_options_read_only_targets_and_numeric_states() {
        let (p, mut spec) = setup("Create.Value.LFO", "Type");
        let mut items = catalogue(&p);
        assert!(spec.typed_edit(json!(1), &items).is_ok());
        assert!(spec.typed_edit(json!(99), &items).is_err());
        items[0].options.reverse();
        assert!(spec.resolve(&items).is_err());
        spec.definition = Some(["wash".into(), "".into(), "Type".into()]);
        assert!(spec.typed_edit(json!(1), &catalogue(&p)).is_err());
        let (p, mut spec) = setup("Create.Color", "Color");
        let mut items = catalogue(&p);
        assert!(spec.typed_edit(json!("#ff3300"), &items).is_ok());
        assert!(spec.typed_edit(json!("red"), &items).is_err());
        items[0].writable = false;
        assert!(spec.typed_edit(json!("#ff3300"), &items).is_err());
        spec.states = Some([
            State {
                label: "off".into(),
                value: 0.,
            },
            State {
                label: "on".into(),
                value: 1.,
            },
        ]);
        assert!(spec.resolve(&catalogue(&p)).is_err());
    }
}
