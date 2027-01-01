//! Timeline review has no transport. Gestures address the revision shown at
//! pointer-down and submit only the lane delta to the shared Stagehand draft.
use super::*;

const STALE: &str = "Timeline preview changed. Select the key again.";

struct Target<'a> {
    rev: u64,
    timeline: usize,
    lane: usize,
    key: usize,
    op: &'a str,
}

impl<'a> Target<'a> {
    fn parse(input: &'a str) -> Option<Self> {
        let mut parts = input.strip_prefix("review:")?.split(':');
        Some(Self {
            rev: parts.next()?.parse().ok()?,
            timeline: parts.next()?.parse().ok()?,
            lane: parts.next()?.parse().ok()?,
            key: parts.next()?.parse().ok()?,
            op: parts.next()?,
        })
    }
}

fn time_range(lane: &Lane, i: usize, end: f64) -> [f64; 2] {
    let min = if i == 0 {
        0.
    } else {
        lane.keys[i - 1].at + 0.000001
    };
    let max = lane.keys.get(i + 1).map_or(end, |next| next.at - 0.000001);
    [min.min(lane.keys[i].at), max.max(lane.keys[i].at)]
}

impl Studio {
    fn review_library(&self, target: &Target<'_>) -> Option<Library> {
        if self.stagehand_draft_version()? != target.rev {
            return None;
        }
        tl::load(self.stagehand_preview_doc()?.source.as_deref()).ok()
    }

    pub(super) fn review_field(&self, k: &str) -> Option<(Value, [f64; 2])> {
        let addr = Target::parse(k)?;
        let lib = self.review_library(&addr)?;
        let t = lib.timelines.values().nth(addr.timeline)?;
        let lane = t.lanes.get(addr.lane)?;
        let key = lane.keys.get(addr.key)?;
        match addr.op {
            "time" => Some((json!(key.at), time_range(lane, addr.key, t.duration))),
            "value" => {
                let d = parameters::catalogue(&self.stagehand_preview_doc()?.project)
                    .into_iter()
                    .find(|d| d.reference == lane.target)?;
                Some((key.value.clone(), [d.min, d.max]))
            }
            _ => None,
        }
    }

    pub(super) fn review_key(&mut self, k: &str, value: Option<Value>) -> Result<(), String> {
        let a = Target::parse(k).ok_or(STALE)?;
        let lib = self.review_library(&a).ok_or(STALE)?;
        let (id, t) = lib.timelines.iter().nth(a.timeline).ok_or(STALE)?;
        if a.op == "timeline" {
            self.sequence.pick(id);
            self.sequence.draft_key = 0;
            return Ok(());
        }
        let lane = t.lanes.get(a.lane).ok_or(STALE)?;
        if a.op == "select" {
            self.sequence.pick(id);
            self.sequence.lane = Some(lane.id.clone());
            self.sequence.draft_key = a.key.min(lane.keys.len().saturating_sub(1));
            return Ok(());
        }
        let i = a.key;
        let mut next = i;
        self.stagehand_edit_lanes(a.rev, id, |lanes| {
            let l = lanes.get_mut(a.lane).ok_or(STALE)?;
            let key = l.keys.get(i).ok_or(STALE)?;
            match a.op {
                "time" => {
                    let [min, max] = time_range(l, i, t.duration);
                    let at = value
                        .as_ref()
                        .and_then(Value::as_f64)
                        .filter(|at| (min..=max).contains(at))
                        .ok_or("Keep this key between its neighbors.")?;
                    l.keys[i].at = at;
                }
                "value" => l.keys[i].value = value.ok_or("Missing key value.")?,
                "insert" => {
                    let right = l.keys.get(i + 1).map_or(t.duration, |k| k.at);
                    if right - key.at < 0.000002 {
                        return Err("No space after this key.".into());
                    }
                    let at = (key.at + right) * 0.5;
                    let value = l.sample(at).unwrap_or_else(|| key.value.clone());
                    let new = Key {
                        at,
                        value,
                        linear: key.linear,
                        ease: key.ease,
                    };
                    next = i + 1;
                    l.keys.insert(next, new);
                }
                "remove" if l.keys.len() > 1 => {
                    l.keys.remove(i);
                    next = i.min(l.keys.len() - 1);
                }
                op if i + 1 < l.keys.len() => {
                    let (_, linear, ease) = op
                        .strip_prefix("curve")
                        .and_then(|n| n.parse::<usize>().ok())
                        .and_then(|n| TRANSITIONS.get(n))
                        .copied()
                        .ok_or(STALE)?;
                    l.keys[i].linear = linear;
                    l.keys[i].ease = ease;
                }
                _ => return Err(STALE.into()),
            }
            Ok(())
        })?;
        self.sequence.draft_key = next;
        Ok(())
    }
}

impl Studio {
    pub(super) fn sequence_review_panel(&self, c: &mut Canvas, r: Box2, offset: f32) -> f32 {
        if r.w < 144. {
            c.caption(r, "Widen Timeline", 11., DIM);
            return 28.;
        }
        let mut y = 8. - offset;
        let w = r.w - 16.;
        let mut row = |height: f32| {
            let b = r.part(8., y, w, height);
            y += height;
            b
        };
        let rev = self.stagehand_draft_version();
        let doc = self.stagehand_preview_doc().unwrap_or(&self.doc);
        c.section(
            row(32.),
            "play",
            "Timeline",
            if rev.is_some() {
                "Edit preview"
            } else {
                "Read only"
            },
        );
        let Ok(lib) = tl::load(doc.source.as_deref()) else {
            c.caption(row(36.), "Cannot load automation", 12., ROSE);
            return y;
        };
        let Some((id, t)) = self.sequence.active(&lib) else {
            c.caption(row(36.), "No timeline in this project", 12., DIM);
            return y;
        };
        let ti = lib.timelines.keys().position(|k| k == id).unwrap();
        if let Some(v) = rev
            && lib.timelines.len() > 1
        {
            for (j, item) in lib.timelines.values().enumerate() {
                c.action(
                    row(44.),
                    format!("seq:review:{v}:{j}:0:0:timeline"),
                    "",
                    &item.name,
                    if ti == j { MINT } else { WHITE },
                );
            }
        } else {
            c.caption(row(32.), &t.name, 13., WHITE);
        }
        let Some(li) = t
            .lanes
            .iter()
            .position(|l| Some(&l.id) == self.sequence.lane.as_ref())
            .or_else(|| (!t.lanes.is_empty()).then_some(0))
        else {
            c.caption(row(36.), "No automation lanes", 12., DIM);
            return y;
        };
        let params = parameters::catalogue(&doc.project);
        for (j, l) in t.lanes.iter().enumerate() {
            let name = params
                .iter()
                .find(|d| d.reference == l.target)
                .map_or(&l.id, |d| &d.label);
            let title = format!("{name} · {} keys", l.keys.len());
            if let Some(v) = rev {
                c.action(
                    row(44.),
                    format!("seq:review:{v}:{ti}:{j}:0:select"),
                    "",
                    &title,
                    if li == j { MINT } else { WHITE },
                );
            } else {
                c.caption(row(32.), &title, 12., if li == j { MINT } else { DIM });
            }
        }
        let l = &t.lanes[li];
        let Some(d) = params.iter().find(|d| {
            d.reference == l.target
                && d.kind == "float"
                && parameters::remote_writable(&doc.project, d)
        }) else {
            c.caption(
                row(32.),
                "Only writable continuous lanes can be edited",
                11.,
                DIM,
            );
            return y;
        };
        let i = self.sequence.draft_key.min(l.keys.len().saturating_sub(1));
        let Some(key) = l.keys.get(i) else {
            c.caption(row(32.), "No keyframes", 12., DIM);
            return y;
        };
        let graph = row(116.);
        let pos = |at: f64, value: f64| {
            p(
                graph.x + 20. + (graph.w - 40.) * (at / t.duration.max(1e-6)).clamp(0., 1.) as f32,
                graph.y + 96.
                    - 76. * ((value - d.min) / (d.max - d.min).max(1e-9)).clamp(0., 1.) as f32,
            )
        };
        let plot = |c: &mut Canvas, lane: &Lane, tone| {
            let mut prev = None;
            for step in 0..=100 {
                let at = t.duration * f64::from(step) / 100.;
                let Some(v) = lane.sample(at).and_then(|v| v.as_f64()) else {
                    continue;
                };
                let pt = pos(at, v);
                if let Some(last) = prev {
                    c.line(last, pt, 1.8, tone);
                }
                prev = Some(pt);
            }
        };
        if rev.is_some()
            && let Ok(old) = self.library_data()
            && let Some(prior) = old.timelines.get(id).and_then(|t| {
                t.lanes
                    .iter()
                    .find(|p| p.id == l.id && p.target == l.target)
            })
            && prior != l
        {
            plot(c, prior, DIM);
            c.caption(row(24.), "Gray · original     Mint · preview", 11., DIM);
        }
        plot(c, l, MINT);
        for (j, k) in l.keys.iter().enumerate() {
            let pt = pos(k.at, k.value.as_f64().unwrap_or(d.min));
            c.dot(
                pt,
                if i == j { 6. } else { 4. },
                if i == j { GOLD } else { WHITE },
            );
            if let Some(v) = rev {
                c.hit(
                    rect(pt.x - 22., pt.y - 22., 44., 44.).crop(graph),
                    format!("seq:review:{v}:{ti}:{li}:{j}:select"),
                    format!("Key {}", j + 1),
                );
            }
        }
        let Some(v) = rev else {
            return y;
        };
        let prefix = format!("seq:review:{v}:{ti}:{li}");
        let addr = format!("{prefix}:{i}");
        let nav = row(44.);
        let mid = (w / 3.).max(44.);
        if i > 0 {
            c.action(
                nav.part(0., 0., mid, 44.),
                format!("{prefix}:{}:select", i - 1),
                "",
                "Previous",
                WHITE,
            );
        }
        c.caption(
            nav.part(mid + 4., 0., w - 2. * mid - 8., 44.),
            &format!("{} / {}", i + 1, l.keys.len()),
            12.,
            GOLD,
        );
        if i + 1 < l.keys.len() {
            c.action(
                nav.part(w - mid, 0., mid, 44.),
                format!("{prefix}:{}:select", i + 1),
                "",
                "Next",
                WHITE,
            );
        }
        self.value_row(
            c,
            row(55.),
            &format!("{addr}:time"),
            "Time (s)",
            json!(key.at),
        );
        self.value_row(
            c,
            row(55.),
            &format!("{addr}:value"),
            "Key value",
            key.value.clone(),
        );
        if i + 1 < l.keys.len() {
            c.caption(row(26.), "Transition to next key", 12., DIM);
            let cols = ((w / 78.) as usize).clamp(1, 5);
            for (j, chunk) in TRANSITIONS.chunks(cols).enumerate() {
                let bar = row(44.);
                let width = w / chunk.len() as f32;
                for (n, &(name, linear, ease)) in chunk.iter().enumerate() {
                    c.action(
                        bar.part(width * n as f32, 0., width - 2., 44.),
                        format!("{addr}:curve{}", j * cols + n),
                        "",
                        name,
                        if key.linear == linear && key.ease == ease {
                            MINT
                        } else {
                            WHITE
                        },
                    );
                }
            }
        }
        if l.keys.get(i + 1).map_or(t.duration, |k| k.at) - key.at >= 0.000002 {
            c.action(
                row(44.),
                format!("{addr}:insert"),
                "plus",
                "Insert key after",
                MINT,
            );
        }
        if l.keys.len() > 1 {
            c.action(row(44.), format!("{addr}:remove"), "", "Remove key", ROSE);
        }
        y + 8.
    }
}
