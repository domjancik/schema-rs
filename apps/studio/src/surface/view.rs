use super::*;
use schema_rs::parameters::Descriptor;

fn readout(d: &Descriptor) -> String {
    let value = if !typed::numeric(d) {
        typed::display(d, &typed::current(d))
    } else {
        d.value
            .map_or_else(|| "missing".into(), |v| format!("{v:.3} {}", d.unit))
    };
    format!(
        "{}  ·  {value}{}",
        d.label,
        if d.writable { "" } else { " · locked" }
    )
}

pub(super) fn paint_widgets(
    doc: Option<&Doc>,
    active_key: Option<&str>,
    context: impl Fn(&Descriptor) -> String,
    c: &mut Canvas,
    area: Box2,
    stack: &Stack,
    items: &[Descriptor],
) {
    let read = |v: &Value| surface::descriptor(items, v).and_then(surface::level);
    let Ok(widgets) = surface::layout(stack, [area.w, area.h], read) else {
        return;
    };
    for widget in widgets {
        let [x, y, w, h] = widget.bounds;
        let q = area.part(x, y, w, h).inset(3.);
        if q.w < 8. || q.h < 8. {
            continue;
        }
        let n = widget.node;
        let field = |key: &str| {
            n.properties
                .get(key)
                .and_then(|v| surface::descriptor(items, v))
        };
        let key = format!("instrument:widget:{}", n.id);
        let active = active_key == Some(key.as_str());

        let label = |name: &str| field(name).map_or_else(|| "Drop parameter".into(), readout);
        c.clip(q);
        c.outline(
            q,
            6.,
            if active && n.behavior == "Button" {
                0x20403e
            } else {
                BASE
            },
            if active { MINT } else { EDGE },
        );
        let inner = q.inset(6.);
        let target = field("Target");
        if let Some(spec) = values::spec(n, items)
            && let Some(d) = target
        {
            let Some(current) = doc.and_then(|doc| {
                if spec.definition.is_some() {
                    return doc.shared_typed_current(&spec).ok();
                }
                let rows = spec.resolve(items).ok()?;
                Some(
                    if rows.iter().all(|d| d.typed_value == rows[0].typed_value) {
                        typed::current(rows[0])
                    } else {
                        Value::Null
                    },
                )
            }) else {
                c.caption(inner, "Control unavailable", 12., GOLD);
                c.pop();
                continue;
            };
            let text = if current.is_null() {
                "Mixed".to_string()
            } else {
                typed::display(d, &current)
            };
            let w = if d.kind == "bool" {
                49.
            } else {
                (inner.w * 0.48).clamp(54., 208.)
            };
            c.caption(
                inner.part(3., 0., (inner.w - w - 9.).max(1.), inner.h),
                &spec.name,
                13.,
                WHITE,
            );
            let r = inner.part(inner.w - w, (inner.h - 32.) / 2., w, 32.);
            if d.kind == "bool" {
                let on = current.as_bool() == Some(true);
                let rail = r.part(1., 5., 46., 22.);
                c.fill(rail, 11., if on { MINT } else { EDGE });
                c.dot(
                    rail.at()
                        + p(
                            if current.is_null() {
                                23.
                            } else if on {
                                35.
                            } else {
                                11.
                            },
                            11.,
                        ),
                    8.,
                    if on { BG } else { WHITE },
                );
            } else {
                c.outline(r, 5., BASE, if q.has(c.at) { MINT } else { EDGE });
                let mut x = 6.;
                if d.kind == "color"
                    && let Ok(rgb) = color_input::parse(&text)
                {
                    c.outline(r.part(6., 7., 18., 18.), 4., rgb, DIM);
                    x = 29.;
                }
                c.caption(
                    r.part(x, 0., (r.w - x - 23.).max(1.), r.h),
                    &text,
                    12.,
                    MINT,
                );
                c.icon(
                    r.at() + p(r.w - 18., 9.),
                    if d.kind == "enum" {
                        "chevron-down"
                    } else {
                        "pencil"
                    },
                    13.,
                    DIM,
                );
            }
            c.pop();
            c.hit(q, key, format!("{} · {text}", spec.name));
            continue;
        }
        if n.properties.contains_key("Shared") {
            if let Ok(spec) = surface::Shared::from_node(n)
                && let Ok(rows) = spec.resolve(items)
            {
                let mixed = rows.iter().any(|d| d.value != rows[0].value);
                let value = spec.position(rows[0]).unwrap_or_default();
                let title = format!("{} · {}", spec.name, rows.len());
                c.caption(
                    inner.part(4., 0., (inner.w - 80.).max(1.), 19.),
                    &title,
                    13.,
                    WHITE,
                );
                let status = if mixed {
                    "Mixed".into()
                } else if let Some(states) = &spec.states {
                    states[usize::from(value >= 0.5)].label.clone()
                } else {
                    format!("{:.2} {}", rows[0].value.unwrap_or_default(), rows[0].unit)
                };
                c.caption(
                    inner.part((inner.w - 76.).max(1.), 0., 76., 19.),
                    &status,
                    12.,
                    MINT,
                );
                if let Some(states) = &spec.states {
                    for (i, state) in states.iter().enumerate() {
                        let q = inner.part(
                            i as f32 * inner.w * 0.5,
                            inner.h * 0.5,
                            inner.w * 0.5,
                            inner.h * 0.5,
                        );
                        let on = !mixed && value == i as f64;
                        c.fill(q.inset(1.), 4., if on { 0x20403e } else { EDGE });
                        c.label(q, &state.label, 12., if on { MINT } else { WHITE });
                    }
                } else {
                    let start = inner.at() + p(0., inner.h * 0.73);
                    c.line(start, start + p(inner.w, 0.), 4., EDGE);
                    if !mixed {
                        let end = start + p(inner.w * value as f32, 0.);
                        c.line(start, end, 4., BLUE);
                        c.dot(end, 6., MINT);
                    }
                }
                c.pop();
                c.hit(q, key, title);
            } else {
                c.caption(inner, "Shared target unavailable", 12., GOLD);
                c.pop();
            }
            continue;
        }
        if inner.h >= 56.
            && n.behavior != "Button"
            && let Some(d) = target
        {
            let y = 20.;
            c.caption(inner.part(4., y, inner.w - 8., 16.), &context(d), 11., DIM);
        }
        let title = match n.behavior.as_str() {
            "Slider" => {
                let t = field("Target").and_then(surface::level).map(|v| v as f32);
                let start = inner.at() + p(0., inner.h * 0.73);
                c.line(start, start + p(inner.w, 0.), 4., EDGE);
                if let Some(t) = t {
                    let end = start + p(inner.w * t, 0.);
                    c.line(start, end, 4., BLUE);
                    c.dot(end, 4. + 3. * widget.level.unwrap_or_default() as f32, MINT);
                }
                if let Some(d) = field("Target").filter(|_| inner.w > 150.) {
                    let tone = if d.writable { MINT } else { GOLD };
                    c.caption(
                        inner.part(4., 0., inner.w - 112., 19.),
                        &d.label,
                        13.,
                        WHITE,
                    );
                    if let Some(x) = d.value {
                        c.scalar(
                            inner.part(inner.w - 102., 0., 71., 19.),
                            x,
                            13.,
                            tone,
                            3,
                            false,
                        );
                    }
                    c.caption(inner.part(inner.w - 26., 0., 25., 19.), &d.unit, 11., DIM);
                    c.pop();
                    c.hit(q, key, label("Target"));
                    continue;
                }
                label("Target")
            }
            "Button" => {
                if let (Some(d), Ok(button)) = (target, surface::button(n)) {
                    let action = buttons::label(d, &button);
                    let current = typed::display(d, &typed::current(d));
                    let title = format!("{action} · {}   {current}", d.label);
                    if inner.h >= 34. && inner.w >= 94. {
                        let y = (inner.h - 34.) * 0.5;
                        let reserve = (inner.w * 0.42).min(105.);
                        let tone = if d.writable { MINT } else { GOLD };
                        c.caption(
                            inner.part(2., y, inner.w - reserve - 6., 17.),
                            &action,
                            13.,
                            tone,
                        );
                        let value = inner.part(inner.w - reserve, y, reserve, 17.);
                        if let Some(v) = d.value {
                            c.scalar(value, v, 12., WHITE, 3, false);
                        } else {
                            c.right(value, &current, 11., WHITE);
                        }
                        let context = if inner.w >= 250. {
                            format!("{} · {}", d.label, context(d))
                        } else {
                            instruments::display_name(d)
                        };
                        c.caption(
                            inner.part(2., y + 18., inner.w - 4., 16.),
                            &context,
                            11.5,
                            DIM,
                        );
                        c.pop();
                        c.hit(q, key, title);
                        continue;
                    }
                    title
                } else {
                    "Assign a parameter".into()
                }
            }
            _ => {
                if let (Some(x), Some(y)) = (field("X"), field("Y"))
                    && inner.h >= 96.
                {
                    let a = context(x);
                    let b = context(y);
                    c.caption(inner.part(0., 18., inner.w, 16.), &a, 11., DIM);
                    if a != b {
                        c.caption(inner.part(0., inner.h - 34., inner.w, 16.), &b, 11., DIM);
                    }
                }
                let tx = field("X").and_then(surface::level);
                let ty = field("Y").and_then(surface::level);
                let center = inner.center();
                c.line(p(center.x, inner.y), p(center.x, inner.end().y), 1., EDGE);
                c.line(p(inner.x, center.y), p(inner.end().x, center.y), 1., EDGE);
                if let (Some(x), Some(y)) = (tx, ty) {
                    c.dot(
                        inner.at() + inner.size() * p(x as f32, 1. - y as f32),
                        6.,
                        MINT,
                    )
                }
                c.caption(
                    inner.part(0., inner.h - 16., inner.w, 16.),
                    &format!("Y · {}", label("Y")),
                    11.,
                    DIM,
                );
                format!("X · {}", label("X"))
            }
        };
        c.caption(
            inner.part(
                0.,
                if n.behavior == "Button" {
                    inner.h / 2. - 9.
                } else {
                    0.
                },
                inner.w,
                18.,
            ),
            &title,
            12.,
            WHITE,
        );
        c.pop();
        c.hit(q, key, title);
    }
}
