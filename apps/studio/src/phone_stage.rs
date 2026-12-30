//! A mobile Stage can reserve an edge for a registered widget. The camera,
//! picking and touch use the same remaining rectangle, even after rotation.
use super::*;

impl Studio {
    pub(crate) fn phone_split(&mut self, id: u32) -> Result<(), String> {
        if !compact(self.size) || !can_pair(self.size) || self.layout.phone.handheld {
            return Err("Rotate your phone or close Handheld to split this view".into());
        }
        let panes = self.layout.phone_tiles(self.size).panes;
        if panes.len() > 1 {
            return self.pane_menu(panes[1].0, 4);
        }
        let (pane, _) = panes.first().ok_or("Choose a panel first")?;
        if id != 0 && id != *pane {
            return Err("Panel no longer visible".into());
        }
        self.pane_menu(*pane, if side_by_side(self.size) { 1 } else { 3 })
    }

    pub(super) fn phone_split_button(&self, c: &mut Canvas, b: Box2) {
        c.action(
            b,
            format!("phonesplit:{}", c.pane),
            "columns",
            "Split",
            WHITE,
        );
    }

    pub(crate) fn open_stage_widget(&mut self, name: &str) -> Result<(), String> {
        if !compact(self.size) || !self.stage_widgets().any(|(k, _)| k == name) {
            return Err("Stage widget unavailable".into());
        }
        let close = self.layout.phone.stage_widget.as_deref() == Some(name);
        self.phone_open("Stage");
        if !close {
            self.layout.phone.stage_widget = Some(name.into());
            self.trace_mode = false;
            self.stage_layers.clean = false;
        }
        Ok(())
    }

    pub(super) fn phone_stage_header(&self, c: &mut Canvas, h: Box2, split: bool) {
        let mut x = h.w - 41.;
        for (key, icon, hint, tone) in [
            ("home", "rotate-ccw", "Fit scene", WHITE),
            (
                "reference",
                "eye",
                if self.trace_mode {
                    "Live view"
                } else {
                    "Reference"
                },
                if self.trace_mode { MINT } else { WHITE },
            ),
        ] {
            if x < 120. {
                break;
            }
            x -= 36.;
            c.action(h.part(x, 2., 34., 34.), key, icon, hint, tone);
        }
        let active = self.layout.phone.stage_widget.as_deref();
        let mut widgets = self.stage_widgets();
        let first = widgets.next();
        let multi = widgets.next().is_some();
        let room = x - 88.;
        let paired = !split && can_pair(self.size) && room >= 96.;
        if paired {
            let w = if room >= 151. { 74. } else { 40. };
            x -= w + 3.;
            let b = h.part(x, 2., w, 34.);
            if let Some(name) = active {
                c.action(b, format!("open:{name}"), "panels-top-left", "Panel", WHITE);
            } else {
                self.phone_split_button(c, b);
            }
        }
        if let Some((name, widget)) = first {
            let w = (x - 89.).min(85.);
            if w < 31. {
                return;
            }
            let on = active.is_some();
            let (key, title) = if multi {
                ("stagekits".into(), "Tools")
            } else {
                (
                    format!("stagekit:{name}"),
                    if on {
                        "Close"
                    } else if split && self.layout.phone.panel == name {
                        "Inline"
                    } else {
                        widget.title
                    },
                )
            };
            c.action(
                h.part(x - w - 2., 2., w, 34.),
                key,
                if on { "x" } else { "layers" },
                title,
                if on { MINT } else { WHITE },
            );
        }
    }

    fn current_stage_widget(&self) -> Option<(&'static str, extensions::StageWidget)> {
        let name = self.layout.phone.stage_widget.as_deref()?;
        self.stage_widgets().find(|(k, _)| *k == name)
    }

    pub(crate) fn stage_widget_region(&self, r: Box2) -> (Box2, Option<Box2>) {
        if !compact(self.size)
            || self.stage_layers.clean
            || self.trace_mode
            || self.current_stage_widget().is_none()
            || r.w < 225.
            || r.h < 120.
        {
            return (r, None);
        }
        if side_by_side(self.size) && r.h >= 136. {
            (
                r.part(0., 0., r.w - 77., r.h),
                Some(r.part(r.w - 74., 0., 74., r.h)),
            )
        } else {
            (
                r.part(0., 0., r.w, r.h - 56.),
                Some(r.part(0., r.h - 53., r.w, 53.)),
            )
        }
    }

    pub(crate) fn paint_stage_widget(&self, c: &mut Canvas, r: Box2) -> Box2 {
        let (scene, bar) = self.stage_widget_region(r);
        let (Some(bar), Some((_, widget))) = (bar, self.current_stage_widget()) else {
            return r;
        };
        c.clip(bar);
        c.fill(bar, 6., BASE);
        c.hit(bar, "body", "Stage tools");
        let vertical = bar.h > bar.w;
        let (length, step) = if vertical { (bar.h, 49.) } else { (bar.w, 63.) };
        let cell = |at: f32, w: f32| {
            if vertical {
                bar.part(3., at + 2., bar.w - 6., w - 4.)
            } else {
                bar.part(at + 2., 3., w - 4., bar.h - 6.)
            }
        };
        let count = widget.actions.len();
        let nav = if count as f32 * step > length {
            40.
        } else {
            0.
        };
        let per_page = (((length - 2. * nav) / step).floor() as usize).clamp(1, count);
        let pitch = (length - 2. * nav) / per_page as f32;
        let pages = count.div_ceil(per_page);
        let page = self.layout.phone.stage_page.min(pages - 1);
        for (i, &(kind, label)) in widget
            .actions
            .iter()
            .skip(page * per_page)
            .take(per_page)
            .enumerate()
        {
            (widget.draw)(self, c, cell(nav + i as f32 * pitch, pitch), kind, label);
        }
        if pages > 1 {
            for (next, pos) in [(false, 0.), (true, length - nav)] {
                let b = cell(pos, nav);
                let available = if next { page + 1 < pages } else { page > 0 };
                let tone = if available { MINT } else { MUTED };
                let axis = if vertical { P::Y } else { P::X } * if next { 1. } else { -1. };
                let center = b.center() - p(0., 5.);
                for sign in [-1., 1.] {
                    c.line(
                        center - axis * 2.5 + sign * axis.perp() * 5.,
                        center + axis * 2.5,
                        1.8,
                        tone,
                    );
                }
                let label = format!("{}/{}", page + 1, pages);
                c.text(
                    b.center() + p(-crate::panel_kit::width(&label, 10.) * 0.5, 3.),
                    label,
                    10.,
                    tone,
                );
                if available {
                    let dir = if next { "next" } else { "previous" };
                    let target = if next { page + 1 } else { page - 1 };
                    c.hit(
                        b,
                        format!("stagekitpage:{target}"),
                        format!("{} · {dir} page · {} of {pages}", widget.title, page + 1),
                    );
                }
            }
        }
        c.pop();
        scene
    }
}
