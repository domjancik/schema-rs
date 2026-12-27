use super::*;

pub(super) fn info(n: &Node, key: &str) -> Option<(&'static str, Vec<String>, [f64; 2])> {
    let defaults = scenic::node_defaults(n).ok()?;
    let v = defaults.get(key)?;
    let spec = scenic::node_spec(n).ok()?;
    let opts = spec
        .as_ref()
        .and_then(|s| s.options.get(key))
        .cloned()
        .unwrap_or_default();
    let ty = spec
        .as_ref()
        .and_then(|s| s.types.get(key))
        .map(String::as_str);
    let mut range = spec
        .as_ref()
        .and_then(|s| s.ranges.get(key))
        .copied()
        .unwrap_or([-1e9, 1e9]);
    let kind = if v.is_boolean() {
        "bool"
    } else if v.is_number() {
        if !opts.is_empty() {
            range = [0., (opts.len() - 1).max(1) as f64];
            "enum"
        } else if matches!(ty, Some("Int32" | "EnumIndex"))
            || matches!(key, "Layer" | "Axis" | "Type" | "Count" | "Shape")
        {
            if spec.is_none() && matches!(key, "Layer" | "Axis" | "Type") {
                range = [0., 2.]
            }
            "integer"
        } else {
            "float"
        }
    } else if scenic::is_color_property(n, key, spec.as_deref()) {
        range = [0., 1.];
        "color"
    } else if v.is_string() {
        "string"
    } else if v
        .as_array()
        .is_some_and(|a| a.len() == 3 && a.iter().all(Value::is_number))
    {
        "vector"
    } else {
        "json"
    };
    Some((kind, opts, range))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ButtonAction {
    Hold { value: Value },
    Toggle { a: Value, b: Value },
    Step { delta: f64 },
    Cycle,
    Set { value: Value },
    Reset,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Button {
    pub action: ButtonAction,
    #[serde(default)]
    pub component: Option<usize>,
}

fn check(d: &Descriptor, v: &Value) -> Result<()> {
    let valid = match d.kind.as_str() {
        "float" | "integer" | "enum" => v.as_f64().is_some_and(|x| {
            (d.min..=d.max).contains(&x)
                && (d.kind == "float" || x.fract() == 0.)
                && (d.kind != "enum" || x < d.options.len() as f64)
        }),
        "bool" => v.is_boolean(),
        "color" => v.as_str().is_some_and(|s| scenic::color(s).is_ok()),
        "vector" => {
            scenic::vector(v).is_ok()
                && v.as_array()
                    .is_some_and(|a| a.len() == 3 && a.iter().all(Value::is_number))
        }
        "string" => v.is_string(),
        "json" => {
            v.is_array() && d.typed_default.is_array()
                || v.is_object() && d.typed_default.is_object()
        }
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(format!("Invalid {} value for {}", d.kind, d.label))
    }
}
pub(super) fn native(d: &Descriptor, def: &Definition, v: &Value) -> Result<Value> {
    if let Some(reason) = &d.reason {
        return Err(reason.clone());
    }
    check(d, v)?;
    match d.kind.as_str() {
        "float" => Ok(json!(def
            .target
            .convert(v.as_f64().unwrap())
            .ok_or("Invalid conversion")?)),
        "integer" | "enum" => Ok(json!(v.as_f64().unwrap() as i64)),
        _ => Ok(v.clone()),
    }
}
fn parts(d: &Descriptor, v: &Value) -> Result<Vec<f64>> {
    match d.kind.as_str() {
        "color" => Ok(scenic::color(v.as_str().ok_or("Expected color")?)?.to_vec()),
        "vector" => Ok(scenic::vector(v)?.to_vec()),
        _ => Err("Components require color or vector".into()),
    }
}
// The public frequency passes through Hz -> seconds -> Hz. Match the
// exact round-trip of the requested endpoint without widening other ranges.
fn same_number(d: &Descriptor, a: &Value, b: &Value) -> bool {
    let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) else {
        return false;
    };
    x == y
        || (d.kind == "float"
            && d.key == "Period"
            && d.unit == "Hz"
            && x > 0.
            && x.recip().recip() == y)
}
pub fn button_value(d: &Descriptor, b: &Button) -> Result<Value> {
    if !d.writable {
        return Err("Read-only control".into());
    }
    let base = d.typed_value.as_ref().ok_or("Unresolved control")?;
    let get = |v: &Value| -> Result<Value> {
        match b.component {
            Some(i) => Ok(json!(*parts(d, v)?.get(i).ok_or("Invalid component")?)),
            None => Ok(v.clone()),
        }
    };
    let current = get(base)?;
    let put = |v: Value| -> Result<Value> {
        let result = if let Some(i) = b.component {
            let mut a = parts(d, base)?;
            let x = v
                .as_f64()
                .filter(|x| (d.min..=d.max).contains(x))
                .ok_or("Invalid component value")?;
            a[i] = x;
            if d.kind == "color" {
                let mut hex = String::from("#");
                for n in a {
                    hex.push_str(&format!("{:02X}", (n * 255.).round() as u8))
                }
                json!(hex)
            } else {
                json!(a)
            }
        } else {
            v
        };
        check(d, &result)?;
        Ok(result)
    };
    use ButtonAction::*;
    match &b.action {
        Reset => put(get(&d.typed_default)?),
        Hold { value } | Set { value } => put(value.clone()),
        Toggle { a, b: other } => {
            let a = put(a.clone())?;
            let other = put(other.clone())?;
            let equal = if d.kind == "color" {
                parts(d, &a)? == parts(d, base)?
            } else if d.kind == "vector" {
                parts(d, &a)? == parts(d, base)?
            } else if a.is_number() {
                same_number(d, &a, base)
            } else {
                a == *base
            };
            Ok(if equal { other } else { a })
        }
        Step { delta }
            if delta.is_finite()
                && *delta != 0.
                && (b.component.is_some() || d.value.is_some()) =>
        {
            let x = current.as_f64().ok_or("Expected numeric control")?;
            put(json!((x + delta).clamp(d.min, d.max)))
        }
        Cycle if d.kind == "enum" && !d.options.is_empty() => put(json!(
            (current.as_f64().ok_or("Missing index")? as usize + 1) % d.options.len()
        )),
        Cycle if d.kind == "bool" => put(json!(!current.as_bool().ok_or("Missing boolean")?)),
        _ => Err("Unsupported button action".into()),
    }
}
// Validate only the affected stack, without cloning layout, assets or other fixtures.
fn validate_payload(project: &Project, d: &Descriptor, value: &Value) -> Result<Value> {
    let mut stack = project.content[&d.fixture][d.layer]
        .clone()
        .ok_or("Missing stack")?;
    let def = &stack
        .root
        .find(d.owner)
        .and_then(|n| n.instrument.as_ref())
        .ok_or("Missing owner")?
        .parameters[d.order]
        .definition;
    let converted = native(d, def, value)?;
    stack
        .root
        .find_mut(d.node.ok_or("Missing target")?)
        .ok_or("Missing target")?
        .properties
        .insert(d.key.clone(), converted.clone());
    scenic::validate(&stack)?;
    Ok(converted)
}
pub fn validate_button(project: &Project, reference: &ParameterRef, button: &Button) -> Result<()> {
    let d = catalogue(project)
        .into_iter()
        .find(|d| &d.reference == reference)
        .ok_or("Missing parameter")?;
    let v = button_value(&d, button)?;
    validate_payload(project, &d, &v)?;
    if let ButtonAction::Toggle { a, b } = &button.action {
        for x in [a, b] {
            let v = button_value(
                &d,
                &Button {
                    component: button.component,
                    action: ButtonAction::Set { value: x.clone() },
                },
            )?;
            validate_payload(project, &d, &v)?;
        }
    }
    Ok(())
}
pub fn button_actions(d: &Descriptor, component: bool) -> Vec<&'static str> {
    if !d.writable
        || d.typed_value.is_none()
        || component && !matches!(d.kind.as_str(), "color" | "vector")
    {
        return vec![];
    }
    let mut a = vec!["hold", "toggle"];
    if component || matches!(d.kind.as_str(), "float" | "integer") {
        a.push("step")
    }
    if matches!(d.kind.as_str(), "bool" | "enum") {
        a.push("cycle")
    }
    a.extend(["set", "reset"]);
    a
}
#[cfg(feature = "remote")]
struct Lease {
    grant: crate::remote::Grant,
    sequence: u64,
    touched: crate::clock::Instant,
}
pub(super) struct Press {
    #[cfg(feature = "remote")]
    lease: Option<Lease>,
    pub reference: ParameterRef,
    pub revision: u64,
    pub key: String,
    pub native: Option<Value>,
    pub value: Value,
}
impl Press {
    pub(super) fn valid(&self, rev: u64) -> bool {
        #[cfg(feature = "remote")]
        if let Some(l) = &self.lease {
            if !l.grant.valid()
                || crate::clock::Instant::now().saturating_duration_since(l.touched)
                    >= std::time::Duration::from_secs(2)
            {
                return false;
            }
        }
        self.revision == rev
    }
}
impl crate::engine::Engine {
    #[cfg(feature = "remote")]
    pub(crate) fn remote_button_edge(
        &mut self,
        owner: &str,
        target: &ParameterRef,
        grant: &crate::remote::Grant,
        sequence: u64,
        release: bool,
    ) -> Result<()> {
        self.gestures.prune(self.revision());
        let l = self
            .gestures
            .1
            .get_mut(owner)
            .filter(|p| &p.reference == target)
            .and_then(|p| p.lease.as_mut())
            .filter(|l| l.sequence == sequence && l.grant.same(grant))
            .ok_or("Inactive press")?;
        if release {
            self.gestures.1.remove(owner);
        } else {
            l.touched = crate::clock::Instant::now();
        }
        Ok(())
    }
    pub(crate) fn held_value(&self, r: &ParameterRef) -> Option<&Value> {
        self.gestures
            .1
            .values()
            .find(|p| p.valid(self.revision()) && &p.reference == r && p.native.is_some())
            .map(|p| &p.value)
    }

    pub(crate) fn held(&self, r: &ParameterRef) -> bool {
        self.held_value(r).is_some()
    }
}
impl EngineSession {
    pub fn cancel_parameter_buttons(&mut self, owner: &str) {
        if !owner.starts_with('@') {
            self.engine.gestures.1.remove(owner);
        }
    }
    pub fn parameter_button(
        &mut self,
        owner: &str,
        target: ParameterRef,
        button: &Button,
        pressed: bool,
        expected: u64,
    ) -> Result<u64> {
        if owner.starts_with('@') {
            return Err("Reserved owner".into());
        }
        if pressed {
            self.service_banks()?;
        }
        self.engine.button_edge(
            owner,
            target,
            button,
            pressed,
            expected,
            #[cfg(feature = "remote")]
            None,
        )
    }
}
impl crate::engine::Engine {
    pub(crate) fn button_edge(
        &mut self,
        owner: &str,
        target: ParameterRef,
        button: &Button,
        pressed: bool,
        expected: u64,
        #[cfg(feature = "remote")] remote: Option<(crate::remote::Grant, u64)>,
    ) -> Result<u64> {
        let rev = self.revision();
        if owner.trim().is_empty() || owner.len() > 256 {
            return Err("Invalid button owner".into());
        }
        if !pressed {
            if self
                .gestures
                .1
                .get(owner)
                .is_some_and(|p| p.reference == target)
            {
                self.gestures.1.remove(owner);
            }
            return Ok(rev);
        }
        if expected != rev {
            return Err("Revision conflict".into());
        }
        self.gestures.prune(rev);
        if let Some(p) = self.gestures.1.get(owner) {
            #[cfg(feature = "remote")]
            if remote.is_some() {
                return Err("Already pressed".into());
            }
            return if p.reference == target {
                Ok(rev)
            } else {
                Err("Owner already pressed".into())
            };
        }
        if self.gestures.1.len() >= 256 || self.drag(&target).is_some() || self.held(&target) {
            return Err("Parameter in use".into());
        }
        let project = self.project();
        let d = catalogue(project)
            .into_iter()
            .find(|d| d.reference == target)
            .ok_or("Missing parameter")?;
        #[cfg(feature = "remote")]
        if remote.is_some() {
            if !remote_writable(project, &d) {
                return Err("Local operator required".into());
            }
            validate_button(project, &target, button)?;
        }
        let value = button_value(&d, button)?;
        let edit = ParameterEdit::SetTyped {
            reference: target.clone(),
            value: value.clone(),
        };
        let (native, revision) = if matches!(button.action, ButtonAction::Hold { .. }) {
            (Some(validate_payload(project, &d, &value)?), rev)
        } else if d.typed_value.as_ref() == Some(&value)
            || d.typed_value
                .as_ref()
                .is_some_and(|base| same_number(&d, &value, base))
        {
            (None, rev)
        } else {
            {
                let cmd = Command::Parameter { edit };
                #[cfg(feature = "remote")]
                if remote.is_some() {
                    self.remote_edit(cmd, false)?;
                } else {
                    self.apply(cmd)?;
                }
                #[cfg(not(feature = "remote"))]
                self.apply(cmd)?;
                (None, self.revision())
            }
        };
        self.gestures.1.insert(
            owner.into(),
            Press {
                #[cfg(feature = "remote")]
                lease: remote.map(|(grant, sequence)| Lease {
                    grant,
                    sequence,
                    touched: crate::clock::Instant::now(),
                }),
                reference: target,
                revision,
                key: d.key,
                native,
                value,
            },
        );
        Ok(revision)
    }
}
