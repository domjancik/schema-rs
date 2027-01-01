//! A temporary phone workspace. Desktop docking and saved project layouts
//! are independent of viewport size, rotation and the soft keyboard.
use crate::*;
#[path = "phone_stage.rs"]
mod stage_tools;

pub(crate) fn side_by_side(size: P) -> bool {
    size.x >= 550. && size.x > size.y
}
pub(crate) fn can_pair(size: P) -> bool {
    side_by_side(size) || size.y - TOP - nav(size) - 7. >= 374.
}

pub fn compact(size: P) -> bool {
    size.x < 850. || size.y < 600.
}
pub(crate) fn nav(size: P) -> f32 {
    if size.y < 500. && size.x >= 550. {
        44.
    } else {
        58.
    }
}
// Drawing and gesture anchoring must agree when the short landscape view
// collapses the duplicate Stack header.
pub(crate) fn hand_nav(size: P) -> f32 {
    if size.y < 740. { 44. } else { nav(size) }
}
pub fn body(size: P, pane: Box2, name: &str, handheld: bool) -> Box2 {
    let title = if name == "Stack" && (size.y < 500. || handheld && size.y < 740. && compact(size))
    {
        1.
    } else {
        39.
    };
    pane.part(1., title, pane.w - 2., pane.h - title - 1.)
}
pub const TOP: f32 = 56.;
const VIRTUAL: u32 = 0xf0000000;
const CHAT: &str = crate::extensions::STAGEHAND;
const PEEK: f32 = 1.;
const SPLIT: f32 = 0.48;
const EXPANDED: f32 = 0.16;

fn sheet_top(height: f32, ratio: f32) -> f32 {
    (height * ratio).round().clamp(102., height - 156.)
}
#[derive(Default, Clone, Debug)]
#[cfg_attr(feature = "dev-reload", derive(Serialize, Deserialize))]
pub struct Phone {
    #[cfg_attr(feature = "dev-reload", serde(skip))]
    composing_chat: bool,
    #[cfg_attr(feature = "dev-reload", serde(default))]
    pub stage_widget: Option<String>,
    #[cfg_attr(feature = "dev-reload", serde(default))]
    pub stage_page: usize,
    pub maximized: Option<u32>,
    pub pair: Option<(u32, u32)>,
    pub panel: String,
    pub full: bool,
    pub ratio: Option<f32>,
    pub pin: Option<u32>,
    #[cfg_attr(feature = "dev-reload", serde(skip))]
    pub handheld: bool,
    // Append only. Virtual IDs of open phone panes must survive toggling providers.
    #[cfg_attr(feature = "dev-reload", serde(default))]
    additional: Vec<String>,
}
impl Layout {
    pub(crate) fn chat_sheet(&self, size: P) -> bool {
        compact(size)
            && !side_by_side(size)
            && !self.phone.handheld
            && self.phone.maximized.is_none()
            && self
                .phone
                .pair
                .is_some_and(|(_, b)| self.kind(b) == Some(CHAT))
    }

    pub(crate) fn snap_chat(&mut self, size: P, moved: bool) {
        let height = size.y - TOP - nav(size) - 7.;
        if !self.chat_sheet(size) || height < 374. {
            return;
        }
        let current = self.phone.ratio.unwrap_or(SPLIT);
        self.phone.ratio = Some(if moved {
            [PEEK, SPLIT, EXPANDED]
                .into_iter()
                .min_by(|a, b| {
                    let distance = |v| (sheet_top(height, v) - sheet_top(height, current)).abs();
                    distance(*a).total_cmp(&distance(*b))
                })
                .unwrap_or(SPLIT)
        } else if current == PEEK {
            SPLIT
        } else if current == SPLIT {
            EXPANDED
        } else {
            PEEK
        });
    }
    pub fn kind(&self, id: u32) -> Option<&str> {
        if id >= VIRTUAL {
            let i = (id - VIRTUAL) as usize;
            return KINDS.get(i).copied().or_else(|| {
                self.phone
                    .additional
                    .get(i - KINDS.len())
                    .map(String::as_str)
            });
        }
        self.items.get(&id).map(String::as_str)
    }
    pub fn phone_id(&self, name: &str) -> u32 {
        if name == "Control"
            && let Some(id) = self.phone.pin
        {
            return id;
        }
        self.items
            .iter()
            .find(|(_, k)| *k == name)
            .map(|(id, _)| *id)
            .unwrap_or_else(|| {
                VIRTUAL
                    + KINDS
                        .iter()
                        .copied()
                        .chain(self.phone.additional.iter().map(String::as_str))
                        .position(|k| k == name)
                        .unwrap_or(3) as u32
            })
    }
    pub(crate) fn register_phone_panel(&mut self, name: &str) -> u32 {
        if !KINDS.contains(&name) && !self.phone.additional.iter().any(|v| v == name) {
            self.phone.additional.push(name.into());
        }
        self.phone_id(name)
    }
    pub fn phone_tiles(&self, size: P) -> Tiles {
        let mut t = Tiles::default();
        let q = rect(5., TOP + 3., size.x - 10., size.y - TOP - nav(size) - 7.);
        if self.phone.handheld {
            t.panes
                .push((self.phone_id("Stack"), handheld::workspace(q, size)));
            return t;
        }
        if let Some(id) = self.phone.maximized.filter(|&id| self.kind(id).is_some()) {
            t.panes.push((id, q));
            return t;
        }
        let stack = self.phone_id("Stack");
        let name = self.phone.panel.as_str();
        let home = matches!(name, "" | "Stack");
        let stage = home && size.y >= 710. && size.x < size.y;
        let side = side_by_side(size);
        if self.chat_sheet(size) && q.h < 440. {
            t.panes.push((self.phone_id(CHAT), q));
            return t;
        }
        let split = !self.phone.full
            && (stage || matches!(name, "Block library" | "Inspector") && (side || q.h >= 452.));
        let tool = self.phone_id(if stage {
            "Stage"
        } else if home {
            "Stack"
        } else {
            name
        });
        let pair = self
            .phone
            .pair
            .filter(|&(a, b)| can_pair(size) && self.kind(a).is_some() && self.kind(b).is_some());
        if !split && pair.is_none() {
            t.panes.push((if home { stack } else { tool }, q));
            return t;
        }
        let (a, b) = pair.unwrap_or(if stage { (tool, stack) } else { (stack, tool) });
        let stage = stage && pair.is_none();
        let ratio = self.phone.ratio.unwrap_or(if stage { 0.30 } else { 0.60 });
        let (first, bar, last) = if side {
            let w = (q.w * ratio).clamp(260., q.w - 254.).round();
            (
                q.part(0., 0., w - 6., q.h),
                q.part(w - 6., 0., 12., q.h),
                q.part(w + 6., 0., q.w - w - 6., q.h),
            )
        } else if self.chat_sheet(size) {
            let h = sheet_top(q.h, self.phone.ratio.unwrap_or(SPLIT));
            (
                q.part(0., 0., q.w, h - 6.),
                q.part(0., h - 6., q.w, 12.),
                q.part(0., h + 6., q.w, q.h - h - 6.),
            )
        } else {
            let h = (q.h * ratio)
                .clamp(
                    if stage { 153. } else { 196. },
                    q.h - if stage { 315. } else { 174. },
                )
                .round();
            (
                q.part(0., 0., q.w, h - 6.),
                q.part(0., h - 6., q.w, 12.),
                q.part(0., h + 6., q.w, q.h - h - 6.),
            )
        };
        t.bars.push((0, side, q, bar));
        t.panes.extend([(a, first), (b, last)]);
        t
    }
}
impl Studio {
    pub(crate) fn resize_chat_for_editor(&mut self) {
        let focused = self.stagehand.composing && self.layout.chat_sheet(self.size);
        let phone = &mut self.layout.phone;
        if focused && !phone.composing_chat {
            phone.ratio = Some(EXPANDED);
        }
        phone.composing_chat = focused;
    }
    pub(crate) fn phone_assistant(&mut self) {
        if !self.panel_available(CHAT) {
            return;
        }
        let companion = if self.layout.phone.panel == CHAT {
            self.layout
                .phone
                .pair
                .and_then(|(a, _)| self.layout.kind(a))
                .unwrap_or("Stage")
        } else {
            match self.layout.phone.panel.as_str() {
                "Inspector" => "Inspector",
                "Event input" => "Event input",
                "" | "Stack" => "Stack",
                _ => "Stage",
            }
        }
        .to_owned();
        if self.layout.phone.panel == CHAT {
            self.phone_open(&companion);
            return;
        }
        self.phone_open(CHAT);
        self.layout.phone.pair =
            Some((self.layout.phone_id(&companion), self.layout.phone_id(CHAT)));
        self.layout.phone.ratio = Some(SPLIT);
    }
    pub fn phone_open(&mut self, k: &str) {
        if !self.panel_available(k) {
            self.say(format!("Enable {k} in Manage extensions first"));
            return;
        }
        if !KINDS.contains(&k) && self.additional_panels().contains(&k) {
            self.layout.register_phone_panel(k);
        }
        self.close_dial();
        self.quick.enabled = false;
        self.browser.editing = false;
        self.dismiss_picker();
        let pair = self
            .stage_companion(k)
            .then(|| (self.layout.phone_id("Stage"), self.layout.phone_id(k)));
        let phone = &mut self.layout.phone;
        phone.stage_widget = None;
        phone.stage_page = 0;
        phone.maximized = None;
        phone.pair = pair;
        phone.ratio = None;
        phone.panel = k.into();
        phone.full = false;
        self.focus.clear();
    }
    pub fn phone_toolbar(&self, c: &mut Canvas) {
        let w = self.size.x;
        let h = self.size.y;
        c.fill(rect(0., 0., w, TOP), 0., 0x101722);
        let start = w - 172.;
        c.heading(p(55., 8.), "Projects", 14., WHITE);
        if start >= 166. && option_env!("SCHEMA_PREVIEW").is_some() {
            c.text(p(120., 11.), "Preview", 10., GOLD);
        }
        let info = if self.node.previewing() {
            self.node.preview_status()
        } else if self.node.has_changes() {
            "Review node edits"
        } else if self.toast > 0. {
            &self.info
        } else {
            &self.doc.project.name
        };
        c.caption(
            rect(55., 28., start - 58., 19.),
            info,
            11.,
            if self.node.previewing() || self.node.has_changes() {
                GOLD
            } else if self.toast > 0. {
                MINT
            } else {
                DIM
            },
        );
        c.hit(rect(0., 0., start, TOP), "open:Projects", "Projects");
        let output = self.output_state();
        if output.busy() || !cfg!(target_arch = "wasm32") && !self.node.devices_remote() {
            let q = rect(50., 25., start - 50., TOP - 25.);
            c.fill(q, 0., 0x101722);
            self.output_footer(c, q, &output);
        } else if self.node.previewing() || self.node.has_changes() {
            c.hit(
                rect(50., 25., start - 50., TOP - 25.),
                "node:changes",
                "Review node edits",
            );
        }
        for (i, (k, icon, t, off)) in [
            ("undo", "undo-2", "Undo", self.undo.is_empty()),
            ("redo", "redo-2", "Redo", self.redo.is_empty()),
            ("save", "save", "Save", false),
            ("phoneactions", "ellipsis", "Project actions", false),
        ]
        .into_iter()
        .enumerate()
        {
            let r = rect(start + i as f32 * 42., 6., 42., 44.);
            if r.has(self.at) {
                c.fill(r.inset(2.), 8., HOVER)
            }
            c.icon(
                r.center() - P::splat(10.),
                icon,
                20.,
                if off { MUTED } else { WHITE },
            );
            c.hit(r, k, t);
        }
        let active = self
            .layout
            .phone
            .maximized
            .and_then(|id| self.layout.kind(id))
            .unwrap_or(&self.layout.phone.panel);
        let active = if self.layout.phone.handheld {
            "Stack"
        } else {
            active
        };
        let height = if self.layout.phone.handheld {
            hand_nav(self.size)
        } else {
            nav(self.size)
        };
        let bar = rect(0., h - height, w, height);
        c.fill(bar, 0., 0x101722);
        c.line(bar.at(), bar.at() + p(w, 0.), 1., EDGE);
        let assistant = self.panel_available(CHAT) && !self.layout.phone.handheld;
        let tab = w / if assistant { 6. } else { 5. };
        for (j, (k, name, title)) in [
            ("open:Stack", "Stack", "Stack"),
            ("open:Block library", "Block library", "Library"),
            ("open:Inspector", "Inspector", "Inspect"),
            ("open:Stage", "Stage", "Stage"),
            (
                "phoneassistant",
                CHAT,
                if tab >= 65. { "Stagehand" } else { "Chat" },
            ),
            ("widgets", "Widgets", "Widgets"),
        ]
        .into_iter()
        .filter(|(_, name, _)| *name != CHAT || assistant)
        .enumerate()
        {
            let icon = crate::menu::widget(name);
            let on = active == name
                || (j == 0 && active.is_empty())
                || (name == "Widgets"
                    && active != CHAT
                    && !matches!(
                        active,
                        "" | "Stack" | "Block library" | "Inspector" | "Stage"
                    ));
            let tone = if on { MINT } else { DIM };
            let b = bar.part(tab * j as f32, 1., tab, height - 1.);
            if on {
                c.fill(b.inset(4.), 9., 0x1b3439);
                c.fill(b.part((tab - 24.) / 2., 0., 24., 2.), 1., MINT)
            }
            let x = b.center().x - crate::panel_kit::width(title, 11.5) * 0.5;
            if height < 50. && tab < 100. {
                c.icon(b.center() - P::splat(10.), icon, 20., tone);
            } else if height < 50. {
                c.icon(p(x - 13., b.center().y - 9.), icon, 18., tone);
                c.text(p(x + 12., b.center().y - 7.), title, 11.5, tone)
            } else {
                c.icon(p(b.center().x - 9., b.y + 8.), icon, 18., tone);
                c.text(p(x, b.y + 31.), title, 11.5, tone);
            }
            c.hit(
                b,
                k,
                match name {
                    "Stack" => "Stack · Hold for Handheld",
                    "Inspector" => "Inspector · Hold for precision wheel",
                    _ => name,
                },
            );
            if name == CHAT && self.stagehand_preview_doc().is_some() {
                c.dot(b.at() + p(b.w - 10., 10.), 3.5, MINT);
            }
        }
    }
    pub fn phone_header(&self, c: &mut Canvas, h: Box2, name: &str) {
        let t = &self.layout.phone;
        let b = h.part(h.w - 40., 0., 40., 39.);
        let stack = name == "Stack";
        let split = self.layout.phone_tiles(self.size).panes.len() > 1;
        if name == "Stage" {
            self.phone_stage_header(c, h, split);
        } else if self.stage_widgets().any(|(title, _)| title == name) && h.w >= 218. {
            c.action(
                h.part(h.w - 134., 2., 92., 34.),
                format!("stagekit:{name}"),
                "layers",
                "Inline",
                MINT,
            );
        } else if !split
            && can_pair(self.size)
            && !matches!(
                name,
                "Stack" | "Fixtures" | "Inspector" | "Output" | "Block library"
            )
            && h.w >= 292.
        {
            self.phone_split_button(c, h.part(h.w - 116., 2., 74., 34.));
        }
        if split || t.maximized == Some(c.pane) {
            let key = if stack && t.pair.is_none() && split {
                "phonestack".into()
            } else {
                format!("solo:{}", c.pane)
            };
            self.panel_button(c, b, c.pane, key);
            return;
        }
        let grow = stack || matches!(name, "Inspector" | "Block library");
        let (k, icon, label) = if stack && t.full && matches!(t.panel.as_str(), "" | "Stack") {
            ("phonefull", "panels-top-left", "Restore preview")
        } else if !stack && grow && t.full {
            ("phonefull", "panels-top-left", "Restore split")
        } else if stack {
            ("blockmenu", "ellipsis", "Block actions")
        } else {
            ("open:Stack", "x", "Back to Stack")
        };
        c.icon(b.center() - P::splat(8.), icon, 16., DIM);
        c.hit(b, k, label)
    }
    pub fn phone_menu(&self, c: &mut Canvas, m: &Popup) {
        let n = m.rows.len().max(1);
        let bottom = self.size.y - nav(self.size);
        let from_nav = m.pos.y >= bottom;
        let from_toolbar = m.pos.y < TOP;
        let available = if from_nav || from_toolbar {
            (bottom - TOP - 12.).max(self.size.y * 0.6)
        } else {
            self.size.y - 20.
        };
        let columns = ((n as f32 * 42. / available).ceil() as usize)
            .clamp(1, if self.size.x > 530. { 4 } else { 2 });
        let rows = n.div_ceil(columns);
        let w = (self.size.x - 16.).min(columns as f32 * 213. + 14.);
        let step = ((available - 12.) / rows as f32).min(44.);
        let h = step * rows as f32 + 12.;
        let mut a = m.pos.min(self.size - p(w + 8., h + 8.)).max(P::splat(8.));
        if from_nav {
            a.y = (bottom - h - 6.).max(8.);
        }
        if from_toolbar {
            a.y = (TOP + 6.).min(self.size.y - h - 8.);
        }
        let r = rect(a.x, a.y, w, h);
        c.outline(r, 10., BASE, 0x52667c);
        c.hit(r, "body", "Menu");
        let stride = (w - 12.) / columns as f32;
        for (i, (key, title)) in m.rows.iter().enumerate() {
            let q = r.part(
                6. + (i % columns) as f32 * stride,
                6. + (i / columns) as f32 * step,
                stride,
                step,
            );
            self.menu_row(c, q, key, title)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheet_snaps_keep_the_origin_and_the_dock() {
        let mut layout = Layout::default();
        let saved = serde_json::to_string(&layout).unwrap();
        let origin = layout.phone_id("Inspector");
        let chat = layout.phone_id(CHAT);
        layout.phone.panel = CHAT.into();
        layout.phone.pair = Some((origin, chat));
        let size = p(390., 844.);
        let height = |l: &Layout| l.phone_tiles(size).panes[1].1.h;
        let split = height(&layout);
        layout.snap_chat(size, false);
        assert!(height(&layout) > split);
        layout.snap_chat(size, false);
        assert!(height(&layout) < split && height(&layout) >= 150.);
        layout.phone.ratio = Some(0.44);
        layout.snap_chat(size, true);
        assert_eq!(height(&layout), split);
        let keyboard = layout.phone_tiles(p(390., 510.));
        assert_eq!(keyboard.panes.len(), 1);
        assert_eq!(keyboard.panes[0].0, chat);
        assert_eq!(layout.phone_tiles(size).panes[0].0, origin);
        assert_eq!(serde_json::to_string(&layout).unwrap(), saved);
    }

    #[test]
    fn responsive_panes_stay_in_bounds_and_do_not_rewrite_the_dock() {
        let mut l = Layout::default();
        let saved = serde_json::to_string(&l).unwrap();
        for size in [
            p(320., 568.),
            p(390., 844.),
            p(844., 390.),
            p(393., 483.),
            p(800., 600.),
            p(915., 412.),
            p(568., 320.),
        ] {
            for name in KINDS {
                l.phone.panel = name.into();
                for ratio in [None, Some(0.), Some(1.)] {
                    l.phone.ratio = ratio;
                    let t = l.tiles(size);
                    assert!((1..=2).contains(&t.panes.len()));
                    assert_eq!(t.panes.len(), t.bars.len() + 1);
                    assert!(t.panes.iter().any(|(i, _)| l.kind(*i) == Some(name)));
                    for (_, q) in &t.panes {
                        assert!(q.x >= 0. && q.y >= TOP && q.w > 0. && q.h > 0.);
                        assert!(q.end().x <= size.x && q.end().y <= size.y - nav(size));
                    }
                    if let [(_, a), (_, b)] = &t.panes[..] {
                        assert!(a.end().x <= b.x || a.end().y <= b.y);
                    }
                }
            }
        }
        assert_eq!(saved, serde_json::to_string(&l).unwrap());
        assert_eq!(l.tiles(p(1440., 900.)).panes.len(), 6);
    }

    #[test]
    fn mobile_panel_does_not_need_a_desktop_instance() {
        let mut l = Layout::default();
        l.items.remove(&2);
        let id = l.phone_id("Block library");
        assert_eq!(l.kind(id), Some("Block library"));
        assert!(!l.items.contains_key(&id));
    }
}
