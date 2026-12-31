//! Presentation-only selection. The ordered layouts and labels use the
//! project's SetAuthoring history, never an editor preference or a save slot.
use super::*;
use schema_rs::surface_tabs;

fn key(op: &str) -> String {
    format!("event:surface:tab:{op}")
}
fn name(pages: &[Stack], base: &str) -> String {
    let prefix: String = base.chars().take(72).collect();
    for i in 1.. {
        let s = if i == 1 {
            prefix.clone()
        } else {
            format!("{prefix} {i}")
        };
        if !pages.iter().any(|p| p.name.eq_ignore_ascii_case(&s)) {
            return s;
        }
    }
    unreachable!()
}

impl Studio {
    pub(super) fn tab_index(&self, pages: &[Stack]) -> usize {
        pages
            .iter()
            .position(|s| Some(s.root.id) == self.tools.surface.tab)
            .unwrap_or(0)
    }
    pub(super) fn next_surface_id(&self, stack: &Stack) -> Result<u64, String> {
        Ok(surface::load(self.doc.source.as_deref())?
            .map_or(0, |s| s.root.max_id())
            .max(stack.root.max_id())
            + 1)
    }
    fn switch_tab(&mut self, id: u64) {
        self.cancel_instrument();
        self.tools.surface.tab = Some(id);
        self.tools.surface.selected = None;
        self.tools.surface.learn = None;
        self.tools.surface.setup = None;
        self.scroll.insert(self.nav.focus, 0.);
    }
    pub(super) fn store_tabs(&mut self, pages: Vec<Stack>) -> Result<(), String> {
        let authoring = surface_tabs::store(self.doc.authored()?.authoring.as_ref(), pages)?;
        self.save_instrument_metadata(
            Command::SetAuthoring {
                authoring: Some(authoring),
            },
            "Edited instrument surface",
        )
    }
    pub(crate) fn rename_surface(&mut self, target: &str, v: &str) -> Result<(), String> {
        self.check_controller_edit()?;
        let id = target.parse::<u64>().map_err(|_| "Missing tab")?;
        let mut pages = surface_tabs::load(self.doc.source.as_deref())?;
        let v = v.trim();
        if v.is_empty() || v.chars().count() > 80 || v.chars().any(char::is_control) {
            return Err("Use a surface name of 1–80 characters".into());
        }
        if pages
            .iter()
            .any(|p| p.root.id != id && p.name.eq_ignore_ascii_case(v))
        {
            return Err("Choose a distinct surface name".into());
        }
        let p = pages
            .iter_mut()
            .find(|p| p.root.id == id)
            .ok_or("Surface removed")?;
        p.name = v.into();
        self.store_tabs(pages)
    }
    pub(super) fn tab_action(&mut self, op: &str) -> Result<(), String> {
        let mut pages = surface_tabs::load(self.doc.source.as_deref())?;
        if op == "brightness" {
            self.check_controller_edit()?;
            let gains = surface::gains::catalogue(&self.doc.authored()?);
            let mut tab = surface::parse(surface::EXAMPLE)?;
            let template = tab.root.find(4).ok_or("Missing slider")?.clone();
            tab.root.children.clear();
            tab.name = name(&pages, "Brightness");
            for gain in gains {
                let mut slider = template.clone();
                bind(&mut slider, "Target", json!(gain.reference));
                tab.root.children.push(slider);
            }
            tab.root.reidentify(&mut self.next_surface_id(&tab)?);
            let id = tab.root.id;
            pages.push(tab);
            self.store_tabs(pages)?;
            self.switch_tab(id);
            return Ok(());
        }
        let i = self.tab_index(&pages);
        let current = pages.get(i).ok_or("Create a surface first")?;
        let (action, arg) = op.split_once(':').unwrap_or((op, ""));
        match action {
            "pick" => {
                let p = pages
                    .iter()
                    .find(|p| p.root.id.to_string() == arg)
                    .ok_or("Surface removed")?;
                self.switch_tab(p.root.id);
                return Ok(());
            }
            "list" => {
                self.menu(
                    pages
                        .iter()
                        .map(|p| (key(&format!("pick:{}", p.root.id)), p.name.clone()))
                        .collect(),
                );
                return Ok(());
            }
            _ => self.check_controller_edit()?,
        }
        let mut rows = Vec::new();
        let selected = match action {
            "menu" => {
                rows.push((key("rename"), "Rename surface…".into()));
                rows.push((key("duplicate"), "Duplicate surface".into()));
                if i > 0 {
                    rows.push((key("left"), "Move left".into()))
                }
                if i + 1 < pages.len() {
                    rows.push((key("right"), "Move right".into()))
                }
                if pages.len() > 1 {
                    rows.push((key("confirm"), "Remove surface…".into()))
                }
                self.menu(rows);
                return Ok(());
            }
            "rename" => {
                self.begin(
                    &format!("surfacename:{}", current.root.id),
                    "Surface name",
                    current.name.clone(),
                );
                return Ok(());
            }
            "new" => {
                rows.push((key("brightness"), "Master and group brightness".into()));
                rows.push((key("duplicate"), format!("Duplicate {}", current.name)));
                for d in catalogue(&self.doc.project).iter().filter(|d| d.writable) {
                    let kind = if typed::numeric(d) { "Slider" } else { "Reset" };
                    rows.push((
                        key(&format!("start:{}", json!(d.reference))),
                        format!("{kind} · {}", self.parameter_name(d)),
                    ));
                }
                self.menu(rows);
                return Ok(());
            }
            "start" | "duplicate" => {
                let mut p = current.clone();
                if action == "start" {
                    let target: Value =
                        serde_json::from_str(arg).map_err(|_| "Missing parameter")?;
                    let params = catalogue(&self.doc.project);
                    let d = surface::descriptor(&params, &target)
                        .filter(|d| d.writable)
                        .ok_or("Parameter unavailable")?;
                    let template = surface::parse(surface::EXAMPLE)?;
                    let mut control = template
                        .root
                        .find(if typed::numeric(d) { 4 } else { 6 })
                        .ok_or("Missing widget")?
                        .clone();
                    bind(&mut control, "Target", target);
                    p.root.children = vec![control];
                    p.name = name(&pages, &d.label);
                } else {
                    p.name = name(&pages, &format!("{} copy", current.name));
                }
                p.root.reidentify(&mut self.next_surface_id(current)?);
                let id = p.root.id;
                pages.insert(i + 1, p);
                id
            }
            "left" | "right" => {
                let id = current.root.id;
                let j = if action == "left" {
                    i.checked_sub(1)
                } else {
                    Some(i + 1)
                }
                .filter(|n| *n < pages.len())
                .ok_or("No adjacent tab")?;
                pages.swap(i, j);
                id
            }
            "confirm" => {
                self.menu(vec![
                    (
                        key(&format!("pick:{}", current.root.id)),
                        "Keep surface".into(),
                    ),
                    (
                        key(&format!("remove:{}", current.root.id)),
                        format!("Remove {} and its widgets", current.name),
                    ),
                ]);
                return Ok(());
            }
            "remove" if pages.len() > 1 && current.root.id.to_string() == arg => {
                pages.remove(i);
                pages[i.min(pages.len() - 1)].root.id
            }
            _ => return Err("Surface selection changed".into()),
        };
        self.cancel_instrument();
        self.store_tabs(pages)?;
        self.switch_tab(selected);
        Ok(())
    }

    pub(super) fn tab_strip(&self, c: &mut Canvas, r: Box2, pages: &[Stack]) {
        let selected = self.tab_index(pages);
        let unit = r.h.min(r.w / 4.);
        let editable =
            !self.preview && !self.node.previewing() && !(self.desk.open && self.desk.locked);
        let mut available = r.w;
        if editable {
            for (op, icon, label) in [("new", "plus", "Add surface"), ("menu", "", "…")] {
                available -= unit + 3.;
                c.action(
                    r.part(available + 3., 0., unit, r.h),
                    key(op),
                    icon,
                    label,
                    if op == "new" { MINT } else { WHITE },
                );
            }
        }
        let visible = ((available / 85.).floor() as usize).max(1).min(pages.len());
        if pages.len() > visible {
            available -= unit + 3.;
            c.action(
                r.part(available + 3., 0., unit, r.h),
                key("list"),
                "layers",
                "All surfaces",
                BLUE,
            );
        }
        let start = selected
            .saturating_sub(visible / 2)
            .min(pages.len() - visible);
        let w = (available / visible as f32).min(164.);
        for (j, page) in pages.iter().enumerate().skip(start).take(visible) {
            let b = r.part((j - start) as f32 * w, 0., w - 3., r.h);
            let active = j == selected;
            c.fill(
                b,
                4.,
                if active {
                    0x1c3a38
                } else if b.has(c.at) {
                    HOVER
                } else {
                    BASE
                },
            );
            if active {
                c.fill(b.part(2., b.h - 2., b.w - 4., 2.), 1., MINT)
            }
            c.caption(
                b.part(8., 0., b.w - 13., b.h),
                &page.name,
                12.,
                if active { MINT } else { DIM },
            );
            c.hit(b, key(&format!("pick:{}", page.root.id)), &page.name);
        }
    }
}
