use super::*;
fn axes(n: &Node, key: &str) -> Option<&'static str> {
    if !n.drivers.contains_key(key) {
        return None;
    }
    drivers::descriptor(n, key)?
        .get("vector_axes")?
        .as_str()
        .filter(|a| matches!(*a, "XYZ" | "RGBA"))
}
impl Studio {
    pub(super) fn vector_rows(&self, c: &mut Canvas, n: &Node, next: &mut impl FnMut(f32) -> Box2) {
        for key in n.drivers.keys() {
            let Some(axes) = axes(n, key) else { continue };
            let q = next(36.);
            let map = n.vector_ranges.get(key);
            let half = q.w * 0.5;
            c.caption(q.part(0., 0., half, 30.), key, 13., WHITE);
            c.btn(
                q.part(half, 0., half, 30.),
                format!("vectormap:toggle:{key}"),
                if map.is_some() { "Use raw" } else { "Map axes" },
                map.is_some(),
            );
            if let Some(map) = map {
                for (i, (axis, range)) in axes.chars().zip(map).enumerate() {
                    let q = next(36.);
                    let width = (q.w - 68.) * 0.5;
                    let overridden = n.drivers.contains_key(&format!("{key}.{axis}"));
                    c.caption(
                        q.part(0., 0., 26., 30.),
                        &axis.to_string(),
                        13.,
                        if overridden { GOLD } else { MINT },
                    );
                    for (side, value) in range.iter().enumerate() {
                        let r = q.part(26. + side as f32 * width, 0., width - 4., 30.);
                        c.outline(r, 5., BASE, EDGE);
                        c.scalar(r.inset(5.), *value, 13., WHITE, 3, false);
                        c.hit(
                            r,
                            format!("field:vector:{i}:{side}:{key}"),
                            format!("{key} {axis} {} {value}", ["start", "end"][side]),
                        );
                    }
                    c.btn(
                        q.part(q.w - 40., 0., 40., 30.),
                        format!("vectormap:flip:{i}:{key}"),
                        "Flip",
                        false,
                    );
                    if overridden {
                        c.caption(next(22.), &format!("{axis} uses its own driver"), 11., GOLD);
                    }
                }
            }
        }
    }
    pub(crate) fn vector_value(&self, path: &str) -> Value {
        let endpoint = || {
            let (i, rest) = path.split_once(':')?;
            let (side, key) = rest.split_once(':')?;
            self.doc
                .node()?
                .vector_ranges
                .get(key)?
                .get(i.parse::<usize>().ok()?)?
                .get(side.parse::<usize>().ok()?)
                .copied()
        };
        json!(endpoint())
    }
    pub(crate) fn edit_vector(&mut self, path: &str, value: Option<Value>) -> Result<(), String> {
        let n = self.doc.node().ok_or("Select the owner")?;
        let (action, rest) = path.split_once(':').ok_or("Missing driver")?;
        let (index, key) = rest.split_once(':').unwrap_or(("", rest));
        let axes = axes(n, key).ok_or("Select an attached vector driver")?;
        let range = if action == "toggle" {
            (!n.vector_ranges.contains_key(key)).then(|| vec![[0., 1.]; axes.len()])
        } else {
            let mut map = n
                .vector_ranges
                .get(key)
                .ok_or("Enable mapping first")?
                .clone();
            let parse = |v: &str| v.parse::<usize>().map_err(|_| "Invalid axis");
            if action == "flip" {
                map.get_mut(parse(index)?).ok_or("Invalid axis")?.swap(0, 1);
            } else {
                let endpoint = map
                    .get_mut(parse(action)?)
                    .ok_or("Invalid axis")?
                    .get_mut(parse(index)?)
                    .ok_or("Invalid endpoint")?;
                *endpoint = value.and_then(|v| v.as_f64()).ok_or("Enter a number")?;
            }
            Some(map)
        };
        self.command_edit(
            self.doc.clone(),
            "Mapped driver axes",
            Command::SetVectorRange {
                fixture: self.doc.fixture.clone(),
                layer: self.doc.layer,
                node: n.id,
                key: key.into(),
                range,
            },
        )
    }
}
