//! One numeric gesture, resolved against every bound public parameter.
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
        let rows = self
            .targets
            .iter()
            .map(|r| {
                items
                    .iter()
                    .find(|d| {
                        d.reference == *r
                            && d.writable
                            && d.value.is_some()
                            && matches!(d.kind.as_str(), "integer" | "float")
                    })
                    .ok_or_else(|| "A shared control target is unavailable or read only".to_owned())
            })
            .collect::<Result<Vec<_>>>()?;
        let first = rows.first().ok_or("Missing control target")?;
        for d in &rows {
            if d.kind != first.kind
                || d.unit != first.unit
                || d.min != first.min
                || d.max != first.max
                || d.curve != first.curve
            {
                return Err("Choose parameters with compatible units, kinds and ranges".into());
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
