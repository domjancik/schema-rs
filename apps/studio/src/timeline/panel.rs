use super::*;

fn buttons(c: &mut Canvas, r: Box2, items: &[(&str, &str, u32)]) {
    let w = (r.w + 5.) / items.len() as f32;
    for (i, (op, name, tone)) in items.iter().enumerate() {
        c.action(
            r.part(i as f32 * w, 0., w - 5., r.h - 5.),
            format!("seq:{op}"),
            "",
            name,
            *tone,
        );
    }
}

impl Studio {
    pub(crate) fn sequence_panel(&mut self, c: &mut Canvas, r: Box2, offset: f32) -> f32 {
        if self.stagehand_busy() {
            return self.sequence_review_panel(c, r, offset);
        }
        self.node.watch_timeline();
        if r.w < 144. {
            c.caption(r, "Widen Timeline", 11., DIM);
            return 28.;
        }
        let mut y = 8. - offset;
        let w = r.w - 16.;
        macro_rules! row {
            ($h:expr) => {{
                let b = r.part(8., y, w, $h);
                y += $h;
                b
            }};
        }
        let Ok(lib) = self.library_data() else {
            c.caption(row!(36.), "Cannot load timeline data", 12., ROSE);
            return y;
        };
        let Some((key, t)) = self.sequence.active(&lib) else {
            c.section(row!(32.), "play", "Timeline", "Seconds · Beats");
            c.caption(
                row!(32.),
                "Arrange exposed parameters, audio and nested clips.",
                12.,
                DIM,
            );
            c.action(row!(34.), "seq:new", "plus", "Create timeline", MINT);
            return y + 8.;
        };
        let snapshot = self.playhead();
        let current = snapshot.selected.as_deref() == Some(key);
        let playing = current && snapshot.audio.playing;
        let time = self.position_of(key);
        let at = now(t, time, self.sequence.beats);
        let top = row!(34.);
        c.action(
            top.part(0., 0., w - 74., 29.),
            "seq:list",
            "layers",
            &t.name,
            WHITE,
        );
        c.action(
            top.part(w - 69., 0., 69., 29.),
            "seq:new",
            "plus",
            "New",
            MINT,
        );
        buttons(
            c,
            row!(36.),
            &[
                if playing {
                    ("pause", "Pause", GOLD)
                } else {
                    ("play", "Play", MINT)
                },
                ("stop", "Stop", WHITE),
                (
                    "loop",
                    "Loop",
                    if current && snapshot.loop_range.is_some() {
                        MINT
                    } else {
                        DIM
                    },
                ),
                (
                    "grid",
                    if self.sequence.beats {
                        "Beats"
                    } else {
                        "Seconds"
                    },
                    BLUE,
                ),
            ],
        );
        if self.node.signed_in() {
            buttons(
                c,
                row!(34.),
                &[(
                    "audition",
                    if self.sequence.media.audition {
                        "Host + local audition"
                    } else {
                        "Host only · Audition here"
                    },
                    GOLD,
                )],
            )
        }
        for note in [
            self.node.timeline_error.as_str(),
            self.sequence.media.status.as_str(),
            snapshot.diagnostics.first().map_or("", String::as_str),
        ] {
            if !note.is_empty() {
                c.caption(row!(26.), note, 12., GOLD)
            }
        }
        let head = row!(30.);
        let part = w / 3.;
        for (i, (op, s)) in [
            ("seek", format!("{:.3} s", time)),
            ("beat", format!("{:.2} beats", t.beat_at(time))),
            ("bpm", format!("{} BPM", self.sequence_read("bpm"))),
        ]
        .iter()
        .enumerate()
        {
            c.action(
                head.part(i as f32 * part, 0., part - 4., 26.),
                format!("field:seq:{op}"),
                "",
                s,
                if i == 0 { MINT } else { WHITE },
            );
        }
        let header = row!(32.);
        let gutter = if w >= 600. {
            (w * 0.22).clamp(168., 218.)
        } else {
            0.
        };
        if gutter > 0. {
            c.section(
                header.part(9., 0., gutter - 21., 32.),
                "",
                "Parameters",
                &t.lanes.len().to_string(),
            );
        }
        let ruler = header.part(gutter + 6., 0., w - gutter - 12., 32.);
        c.fill(ruler, 4., BASE);
        let x = |sec: f64| ruler.x + (sec / t.duration).clamp(0., 1.) as f32 * ruler.w;
        let count = (ruler.w / 58.).floor().max(2.) as usize;
        let span = if self.sequence.beats {
            t.beat_at(t.duration)
        } else {
            t.duration
        };
        let aim = span / count as f64;
        let base = 10_f64.powf(aim.log10().floor());
        let interval = if self.sequence.beats {
            2_f64.powf(aim.log2().ceil())
        } else {
            base * [1., 2., 5., 10.]
                .into_iter()
                .find(|k| k * base >= aim)
                .unwrap_or(10.)
        };
        let mut ticks = vec![];
        for j in 0..=count {
            let v = j as f64 * interval;
            if v >= span {
                break;
            }
            let xx = x(if self.sequence.beats {
                t.seconds_at(v)
            } else {
                v
            });
            ticks.push(xx);
            c.line(p(xx, ruler.y + 21.), p(xx, ruler.y + 30.), 1., DIM);
            c.caption(
                rect(xx + 3., ruler.y, (ruler.x + ruler.w - xx - 3.).max(0.), 22.),
                format!("{v:.3}")
                    .trim_end_matches('0')
                    .trim_end_matches('.'),
                10.,
                DIM,
            )
        }
        for mark in &t.tempo {
            let xx = x(mark.at);
            c.line(p(xx, ruler.y + 21.), p(xx, ruler.y + 31.), 2., GOLD);
        }
        c.hit(ruler, "slider:seq:seek", "Seek");
        let targets = self.automation_targets();
        for (index, l) in t.lanes.iter().enumerate() {
            let active = self.sequence.lane.as_ref() == Some(&l.id);
            let h = if gutter > 0. {
                if active { 114. } else { 94. }
            } else if active {
                96.
            } else {
                74.
            };
            let b = row!(h);
            let tone = if l.muted {
                MUTED
            } else {
                [MINT, BLUE, LILAC, GOLD, ROSE][index % 5]
            };
            c.outline(
                b.part(0., 0., w, h - 4.),
                5.,
                if active { 0x142431 } else { BASE },
                if active { MINT } else { EDGE },
            );
            let d = targets.iter().find(|d| d.reference == l.target);
            let label = d
                .map(|d| d.label.clone())
                .unwrap_or_else(|| format!("Missing · {}", l.target.parameter));
            let numeric = d.is_some_and(|d| matches!(d.kind.as_str(), "float" | "integer"));
            let state = if l.muted {
                "Muted"
            } else if l.stack.is_none() {
                "Keys"
            } else if l.keys.is_empty() {
                "Stack"
            } else {
                "Keys × Stack"
            };
            let value = snapshot
                .values
                .iter()
                .find(|(r, _)| current && !l.muted && r == &l.target)
                .map(|(_, v)| v.clone())
                .or_else(|| l.sample(time));
            let text = match (value.as_ref().and_then(Value::as_f64), d) {
                (Some(v), Some(d)) if numeric => format!("{v:.2} {}", d.unit),
                _ => value.map(|v| v.to_string()).unwrap_or_default(),
            };
            let ink = if d.is_some() { WHITE } else { DANGER };
            if gutter > 0. {
                c.fill(b.part(6., 10., 3., h - 24.), 1.5, tone);
                c.caption(b.part(18., 8., gutter - 25., 21.), &label, 14., ink);
                c.caption(
                    b.part(18., 30., gutter - 25., 18.),
                    &l.target.instance,
                    11.5,
                    DIM,
                );
                c.caption(b.part(18., h - 36., gutter - 79., 22.), &text, 13., tone);
                c.right(b.part(gutter - 81., h - 36., 76., 22.), state, 10., DIM);
            } else {
                c.caption(b.part(8., 1., w - 88., 22.), &label, 12., ink);
                c.right(
                    b.part(w - 80., 1., 73., 22.),
                    if l.muted || text.is_empty() {
                        state
                    } else {
                        &text
                    },
                    11.,
                    tone,
                );
            }
            c.hit(b, format!("seq:lane:{}", l.id), &label);
            let top = b.y + if gutter > 0. { 13. } else { 29. };
            let bottom = b.y + h - 16.;
            let yy = |v: &Value| {
                let n = match (d, v.as_f64(), v.as_bool()) {
                    (Some(d), Some(v), _) => {
                        ((v - d.min) / (d.max - d.min).max(1e-9)).clamp(0., 1.) as f32
                    }
                    (_, _, Some(v)) => {
                        if v {
                            1.
                        } else {
                            0.
                        }
                    }
                    _ => 0.5,
                };
                bottom - (bottom - top) * n
            };
            let selected = segment(l, at).filter(|_| active);
            if let Some(i) = selected {
                let start = x(l.keys[i].at);
                c.fill(
                    rect(
                        start,
                        top - 6.,
                        x(l.keys[i + 1].at) - start,
                        bottom - top + 12.,
                    ),
                    2.,
                    crate::panel_kit::blend(BASE, tone, 12),
                );
            }
            for &tx in &ticks {
                c.line(p(tx, top - 4.), p(tx, bottom + 4.), 1., EDGE);
            }
            for y in [top, (top + bottom) * 0.5, bottom] {
                c.line(p(ruler.x, y), p(ruler.x + ruler.w, y), 1., EDGE);
            }
            if let (Some(first), Some(last)) = (l.keys.first(), l.keys.last()) {
                c.line(
                    p(ruler.x, yy(&first.value)),
                    p(x(first.at), yy(&first.value)),
                    1.,
                    tone,
                );
                c.line(
                    p(x(last.at), yy(&last.value)),
                    p(ruler.x + ruler.w, yy(&last.value)),
                    1.,
                    tone,
                );
            }
            for (i, pair) in l.keys.windows(2).enumerate() {
                let (a, z) = (&pair[0], &pair[1]);
                let mut from = p(x(a.at), yy(&a.value));
                let to = p(x(z.at), yy(&z.value));
                let weight = if Some(i) == selected { 2.8 } else { 1.8 };
                c.hit(
                    rect(from.x, top - 5., to.x - from.x, bottom - top + 10.),
                    format!("seq:segment:{}:{i}", l.id),
                    format!("{label} · {} – {} s", a.at, z.at),
                );
                if !numeric || !a.linear {
                    let bend = p(to.x, from.y);
                    c.line(from, bend, weight, tone);
                    from = bend;
                } else if a.ease.is_some() {
                    let n = ((to.x - from.x) / 4.).ceil().clamp(2., 96.) as usize;
                    for j in 1..n {
                        let sec = a.at + (z.at - a.at) * j as f64 / n as f64;
                        if let Some(v) = l.sample(sec) {
                            let point = p(x(sec), yy(&v));
                            c.line(from, point, weight, tone);
                            from = point;
                        }
                    }
                }
                c.line(from, to, weight, tone);
            }
            for (i, k) in l.keys.iter().enumerate() {
                let pos = p(x(k.at), yy(&k.value));
                let hit = rect(pos.x - 10., pos.y - 10., 20., 20.).crop(b);
                c.hit(
                    hit,
                    format!("seq:point:{}:{i}", l.id),
                    format!("{label} · {} s", k.at),
                );
                let hot = hit.has(c.at) || selected.is_some_and(|s| s == i || s + 1 == i);
                c.dot(pos, if hot { 5. } else { 4. }, tone);
                c.dot(
                    pos,
                    if hot { 2.7 } else { 2.2 },
                    if hot { WHITE } else { BG },
                );
            }
        }
        for clip in &t.clips {
            let b = row!(39.);
            let (label, tone) = match &clip.source {
                Source::Audio(i) => (&lib.assets[i].name, BLUE),
                Source::Timeline(i) => (&lib.timelines[i].name, GOLD),
            };
            let tone = if clip.muted { MUTED } else { tone };
            let xx = x(clip.start);
            let width = (x(clip.start + clip.duration) - xx).max(2.);
            c.outline(
                b.part(0., 0., w, 35.),
                5.,
                BASE,
                if self.sequence.clip.as_ref() == Some(&clip.id) {
                    tone
                } else {
                    EDGE
                },
            );
            c.fill(rect(xx, b.y + 27., width.min(b.x + w - xx), 4.), 2., tone);
            c.caption(
                b.part(7., 0., w - 14., 26.),
                &format!(
                    "{} · {:.2}–{:.2}s",
                    label,
                    clip.start,
                    clip.start + clip.duration
                ),
                12.,
                tone,
            );
            c.hit(b, format!("seq:clip:{}", clip.id), label);
        }
        let xx = x(time);
        c.line(p(xx, ruler.y), p(xx, r.y + y - 3.), 1.5, MINT);
        y += 5.;
        buttons(
            c,
            row!(36.),
            &[
                ("parameter", "+ Parameter", MINT),
                ("nest", "+ Nested", GOLD),
                ("audio", "+ Audio", BLUE),
            ],
        );
        if let Some(l) = self.sequence.selected_lane(t) {
            c.section(row!(28.), "", "Automation", &format!("At {at:.3} s"));
            if !l.keys.is_empty() {
                buttons(
                    c,
                    row!(32.),
                    &[("previous", "Previous key", DIM), ("next", "Next key", DIM)],
                );
            }
            let d = targets.iter().find(|d| d.reference == l.target);
            if d.is_some_and(|d| matches!(d.kind.as_str(), "integer" | "float")) {
                if let Some(i) = segment(l, at) {
                    let k = &l.keys[i];
                    c.section(
                        row!(25.),
                        "",
                        "Transition",
                        &format!("{} – {} s", k.at, l.keys[i + 1].at),
                    );
                    let cols = if w >= 360. {
                        5
                    } else if w >= 214. {
                        3
                    } else {
                        2
                    };
                    for (j, chunk) in TRANSITIONS.chunks(cols).enumerate() {
                        let bar = row!(36.);
                        let width = (bar.w + 5.) / chunk.len() as f32;
                        for (n, (name, linear, ease)) in chunk.iter().enumerate() {
                            let tone = if k.linear == *linear && k.ease == *ease {
                                MINT
                            } else {
                                WHITE
                            };
                            c.action(
                                bar.part(n as f32 * width, 0., width - 5., 31.),
                                format!("seq:transition:{}", j * cols + n),
                                "",
                                name,
                                tone,
                            );
                        }
                    }
                } else {
                    c.caption(
                        row!(25.),
                        if l.keys.len() < 2 {
                            "Add two keys to set a transition"
                        } else {
                            "Select a segment to set its transition"
                        },
                        11.,
                        DIM,
                    );
                }
                self.value_row(
                    c,
                    row!(55.),
                    "seq:value",
                    "Key value",
                    self.sequence_read("value"),
                );
                buttons(
                    c,
                    row!(34.),
                    &[
                        ("stack", "Stack…", BLUE),
                        ("key", "Add key", MINT),
                        ("unkey", "Clear key", WHITE),
                    ],
                );
                if let Some(stack) = &l.stack {
                    if stack.root.behavior == "Create.Value.LFO"
                        && stack.root.properties.contains_key("Period")
                    {
                        let q = row!(34.);
                        c.action(
                            q.part(0., 0., w * 0.62 - 3., 29.),
                            "field:seq:period",
                            "pencil",
                            &format!("Period · {} s", self.sequence_read("period")),
                            BLUE,
                        );
                        c.action(
                            q.part(w * 0.62, 0., w * 0.38, 29.),
                            "field:seq:stack",
                            "",
                            "Stack JSON",
                            DIM,
                        );
                    } else {
                        c.action(
                            row!(31.),
                            "field:seq:stack",
                            "pencil",
                            &format!("Stack JSON · {}", stack.name),
                            BLUE,
                        );
                    }
                    if l.keys.is_empty() {
                        c.caption(
                            row!(24.),
                            "Stack drives the full range · add a key to modulate",
                            11.,
                            DIM,
                        )
                    } else {
                        buttons(
                            c,
                            row!(34.),
                            &[("direct", "Use stack only · clear keys", GOLD)],
                        )
                    }
                }
                self.value_row(
                    c,
                    row!(55.),
                    "seq:manual",
                    "Live override",
                    self.sequence_read("manual"),
                );
            } else {
                c.action(
                    row!(32.),
                    "field:seq:value",
                    "pencil",
                    &format!("Key · {}", self.sequence_read("value")),
                    MINT,
                );
                buttons(c, row!(34.), &[("unkey", "Clear key", WHITE)]);
            }
            buttons(
                c,
                row!(34.),
                &[
                    ("release", "Release", MINT),
                    ("mute", if l.muted { "Unmute" } else { "Mute" }, WHITE),
                    ("delete", "Remove", ROSE),
                ],
            );
        }
        if let Some(item) = self.sequence.selected_clip(t) {
            match &item.source {
                Source::Timeline(i) => buttons(
                    c,
                    row!(35.),
                    &[
                        (&format!("pick:{i}"), "Open linked", BLUE),
                        (&format!("fork:{}", item.id), "Make independent", GOLD),
                    ],
                ),
                Source::Audio(i) => buttons(
                    c,
                    row!(35.),
                    &[(&format!("relink:{i}"), "Relink audio", BLUE)],
                ),
            }
            for pair in [
                [("start", "Start"), ("length", "Length")],
                [("offset", "Offset"), ("rate", "Speed")],
            ] {
                let a = row!(31.);
                for (j, (field, name)) in pair.into_iter().enumerate() {
                    let value = if field == "length" {
                        item.duration
                    } else {
                        self.sequence_read(field).as_f64().unwrap_or_default()
                    };
                    c.action(
                        a.part(j as f32 * w / 2., 0., w / 2. - 4., 27.),
                        format!("field:seq:{field}"),
                        "",
                        &format!("{name} {value:.2}"),
                        WHITE,
                    );
                }
            }
            self.value_row(c, row!(55.), "seq:gain", "Gain", json!(item.gain));
            buttons(
                c,
                row!(34.),
                &[
                    ("loopclip", "Repeat", if item.looped { MINT } else { DIM }),
                    (
                        "muteclip",
                        if item.muted { "Unmute" } else { "Mute" },
                        WHITE,
                    ),
                    ("deleteclip", "Remove", ROSE),
                ],
            );
        }
        c.section(row!(26.), "", "Timeline", "Gold ticks · tempo changes");
        if t.tempo.iter().any(|p| (p.at - at).abs() < 1e-6) {
            buttons(c, row!(32.), &[("tempo", "Remove tempo change", DIM)])
        }
        let a = row!(31.);
        c.action(
            a.part(0., 0., w * 0.6 - 4., 28.),
            "field:seq:name",
            "pencil",
            &t.name,
            WHITE,
        );
        c.action(
            a.part(w * 0.6, 0., w * 0.4, 28.),
            "field:seq:duration",
            "",
            &format!("{} s", t.duration),
            WHITE,
        );
        y + 6.
    }
}
