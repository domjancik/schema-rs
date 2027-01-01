//! One editor for exposed values, wherever the parameter is shown.
use super::*;

pub(crate) fn numeric(d: &Descriptor) -> bool {
    matches!(d.kind.as_str(), "float" | "integer")
}

pub(crate) fn current(d: &Descriptor) -> Value {
    if numeric(d) {
        json!(d.value)
    } else {
        d.typed_value.clone().unwrap_or(Value::Null)
    }
}
pub(crate) fn display(d: &Descriptor, v: &Value) -> String {
    if d.kind == "enum"
        && let Some(label) = v.as_u64().and_then(|i| d.options.get(i as usize))
    {
        return label.clone();
    }
    if d.kind == "color"
        && let Some(s) = v.as_str()
    {
        return s.to_owned();
    }
    match v {
        Value::Bool(x) => if *x { "On" } else { "Off" }.into(),
        Value::String(s) => s.lines().next().unwrap_or_default().into(),
        Value::Array(a) if d.kind == "vector" => a
            .iter()
            .filter_map(Value::as_f64)
            .map(block::compact_number)
            .collect::<Vec<_>>()
            .join(" · "),
        Value::Number(x) => x.as_f64().map(block::compact_number).unwrap_or_default(),
        Value::Null => "Unavailable".into(),
        _ => v.to_string(),
    }
}
pub(crate) fn axis(d: &Descriptor, i: usize) -> String {
    let letters = if d.kind == "color" { "RGBA" } else { "XYZW" };
    letters
        .chars()
        .nth(i)
        .map(|c| c.to_string())
        .unwrap_or_else(|| format!("{}", i + 1))
}
impl Studio {
    pub(crate) fn typed_parameter_cell(
        &self,
        c: &mut Canvas,
        b: Box2,
        d: &Descriptor,
        inline: Option<u64>,
    ) {
        let title = display_name(d);
        let current = current(d);
        let text = display(d, &current);
        let prefix = inline.map_or_else(String::new, |id| format!("inline:{id}:"));
        let key = format!("{prefix}instrument:value:{}", token(&d.reference));
        let toggle = d.kind == "bool";
        let w = if toggle { 46. } else { (b.w * 0.54).max(46.) };
        let r = b.part(b.w - w, 0., w, b.h);
        c.caption(
            b.part(4., 0., (b.w - w - 9.).max(1.), b.h),
            &title,
            12.,
            WHITE,
        );
        if toggle {
            let on = current.as_bool() == Some(true);
            let rail = r.part(3., (r.h - 20.) / 2., 40., 20.);
            c.fill(rail, 10., if on { MINT } else { EDGE });
            c.dot(
                rail.at() + p(if on { 30. } else { 10. }, 10.),
                7.,
                if on { BG } else { WHITE },
            );
        } else {
            c.outline(r, 5., BASE, if b.has(c.at) { MINT } else { EDGE });
            let mut x = 7.;
            if d.kind == "color"
                && let Ok(rgb) = color_input::parse(&text)
            {
                c.outline(r.part(6., (r.h - 15.) / 2., 15., 15.), 4., rgb, DIM);
                x = 26.;
            }
            c.caption(r.part(x, 0., (w - x - 22.).max(1.), r.h), &text, 12., MINT);
            c.icon(
                r.at() + p(w - 19., (r.h - 13.) / 2.),
                if matches!(d.kind.as_str(), "vector" | "enum") {
                    "chevron-down"
                } else {
                    "pencil"
                },
                13.,
                DIM,
            );
        }
        let hint = format!("{title} · {text}");
        if b.has(c.at) {
            c.port_hint = Some(hint.clone())
        }
        c.hit(b, key, hint);
    }

    fn set_typed_parameter(&mut self, d: &Descriptor, value: Value) -> Result<(), String> {
        if !d.writable {
            return Err("Parameter is read only".into());
        }
        self.parameter_command(ParameterEdit::SetTyped {
            reference: d.reference.clone(),
            value,
        })
    }
    pub(super) fn typed_action(&mut self, op: &str, key: &str) -> Result<(), String> {
        let (index, key) = if op == "value" {
            (None, key)
        } else {
            let (i, k) = key.split_once(':').ok_or("Choose a value")?;
            (Some(i.parse::<usize>().map_err(|_| "Invalid option")?), k)
        };
        let d = self.public_descriptor(key).ok_or("Parameter unavailable")?;
        if !d.writable {
            return Err("Parameter is read only".into());
        }
        let v = current(&d);
        if numeric(&d) {
            self.action(&format!("field:public:{key}"));
            return Ok(());
        }
        match d.kind.as_str() {
            "bool" => {
                return self.set_typed_parameter(&d, json!(!v.as_bool().ok_or("Invalid switch")?));
            }
            "enum" => {
                if let Some(i) = index {
                    return self.set_typed_parameter(&d, json!(i));
                } else {
                    self.menu(
                        d.options
                            .iter()
                            .enumerate()
                            .map(|(i, label)| {
                                (format!("instrument:option:{i}:{key}"), label.clone())
                            })
                            .collect(),
                    );
                }
            }
            "vector" => {
                if let Some(i) = index {
                    self.begin(
                        &format!("publicaxis:{i}:{key}"),
                        &format!("{} · {}", d.label, axis(&d, i)),
                        v[i].to_string(),
                    )
                } else {
                    self.menu(
                        v.as_array()
                            .ok_or("Expected vector")?
                            .iter()
                            .enumerate()
                            .map(|(i, x)| {
                                (
                                    format!("instrument:axis:{i}:{key}"),
                                    format!("{}   {}", axis(&d, i), display(&d, x)),
                                )
                            })
                            .collect(),
                    );
                }
            }
            "color" => self.begin(
                &format!("publiccolor:{key}"),
                &d.label,
                v.as_str().unwrap_or_default().into(),
            ),
            "string" => self.begin(
                &format!("publictext:{key}"),
                &d.label,
                v.as_str().unwrap_or_default().into(),
            ),
            _ => self.begin(
                &format!("publicjson:{key}"),
                &d.label,
                serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?,
            ),
        }
        Ok(())
    }
    pub(crate) fn write_typed(&mut self, op: &str, key: &str, text: &str) -> Result<(), String> {
        if op == "publiccolor"
            && let Some(widget) = key.strip_prefix("widget:")
        {
            return self.set_surface_value(widget, json!(text));
        }
        let (axis, key) = if op == "publicaxis" {
            let (i, key) = key.split_once(':').ok_or("Missing axis")?;
            (Some(i.parse::<usize>().map_err(|_| "Invalid axis")?), key)
        } else {
            (None, key)
        };
        let d = self.public_descriptor(key).ok_or("Parameter unavailable")?;
        let value = if let Some(i) = axis {
            let mut v = current(&d);
            let x = text
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or("Enter a finite number")?;
            *v.get_mut(i).ok_or("Missing vector axis")? = json!(x);
            v
        } else if op == "publicjson" {
            serde_json::from_str(text).map_err(|e| e.to_string())?
        } else {
            json!(text)
        };
        self.set_typed_parameter(&d, value)
    }
}
