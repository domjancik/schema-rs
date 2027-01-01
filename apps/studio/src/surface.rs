//! Experimental instrument page in Local input, shared by desktop and WASM.
use crate::*;
use schema_rs::{parameters::catalogue, surface};
pub(crate) mod buttons;
mod play;
use instruments::typed;
pub(crate) fn is_gesture(key: &str) -> bool {
    [
        "instrument:widget:",
        "instrument:control:",
        "instrument:parameter:",
    ]
    .iter()
    .any(|prefix| key.starts_with(prefix))
}
#[cfg(any(test, target_arch = "wasm32"))]
mod portable;
mod profiles;
mod replica;
mod tabs;
mod values;
mod view;

#[derive(Default)]
pub(crate) struct Panel {
    pub open: bool,
    setup: Option<buttons::Setup>,
    pub(crate) learn: Option<(u64, schema_rs::parameters::ParameterRef)>,
    selected: Option<u64>,
    tab: Option<u64>,
    replica: replica::Replica,
    profile: Option<schema_rs::bindings::Profile>,
    pub page: usize,
    pointer: play::Pointer,
    pub stroke: Option<(Command, f32, u64)>,
    pub pending: Option<Command>,
    gains: std::cell::RefCell<Option<(u64, Vec<schema_rs::parameters::Descriptor>)>>,
}

fn has_gain(n: &Node) -> bool {
    n.properties
        .get("Target")
        .is_some_and(|t| t["instance"] == "@gain")
        || n.children.iter().any(has_gain)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tab_tests;
#[cfg(test)]
mod tests;

fn surface_height(n: &Node) -> f32 {
    widget_height(n, false)
}

// Containers split evenly. The compact floor keeps each cell playable
// after the six pixels of space shared between adjacent widgets.
fn widget_height(n: &Node, compact: bool) -> f32 {
    let largest = || {
        n.children
            .iter()
            .map(|child| widget_height(child, compact))
            .fold(0., f32::max)
    };
    match n.behavior.as_str() {
        "Row" => largest(),
        "Column" | "Surface" => largest() * n.children.len() as f32,
        "XY Pad" => {
            if compact {
                84.
            } else {
                146.
            }
        }
        "Button" => {
            if compact {
                52.
            } else {
                54.
            }
        }
        _ => {
            if compact {
                64.
            } else {
                78.
            }
        }
    }
}

fn bind(n: &mut Node, key: &str, v: Value) {
    n.properties.remove("Shared");
    if let Some(d) = n.drivers.get_mut("Level") {
        d.properties.insert("Target".into(), v.clone());
    }
    n.properties.insert(key.into(), v);
}

fn parent(n: &mut Node, id: u64) -> Option<(&mut Node, usize)> {
    if let Some(i) = n.children.iter().position(|c| c.id == id) {
        return Some((n, i));
    }
    n.children.iter_mut().find_map(|c| parent(c, id))
}

impl Studio {
    fn surface_stack(&self) -> Result<Option<Stack>, String> {
        let pages = schema_rs::surface_tabs::load(self.doc.source.as_deref())?;
        Ok(pages.get(self.tab_index(&pages)).cloned())
    }
    fn save_surface(&mut self, mut stack: Stack) -> Result<(), String> {
        let mut pages = schema_rs::surface_tabs::load(self.doc.source.as_deref())?;
        if pages.is_empty() {
            pages.push(stack)
        } else {
            let i = self.tab_index(&pages);
            stack.root.id = pages[i].root.id;
            pages[i] = stack;
        }
        self.store_tabs(pages)
    }
    // Preserve the editor envelope in Studio's timeline. Layout is never playback state.
    pub(crate) fn save_instrument_metadata(
        &mut self,
        command: Command,
        label: &str,
    ) -> Result<(), String> {
        let Command::SetAuthoring { authoring } = command else {
            return Err("Expected instrument metadata".into());
        };
        self.edit(label, |doc| {
            doc.project.authoring = authoring;
            doc.read_authoring()
        })
    }
    fn check_controller_edit(&self) -> Result<(), String> {
        if self.preview || self.node.previewing() || (self.desk.open && self.desk.locked) {
            return Err("Unlock local editing to change controller assignments".into());
        }
        Ok(())
    }
    pub(crate) fn arm_learn(
        &mut self,
        reference: schema_rs::parameters::ParameterRef,
    ) -> Result<(), String> {
        self.check_controller_edit()?;
        if !catalogue(&self.doc.project)
            .iter()
            .any(|d| d.reference == reference && d.writable)
        {
            return Err("Choose a writable parameter".into());
        }
        self.cancel_instrument();
        self.tools.surface.learn = Some((self.serial, reference));
        self.tools.surface.page = 1;
        self.tools.surface.open = true;
        Ok(())
    }
    pub(crate) fn surface_action(&mut self, op: &str) -> Result<(), String> {
        if let Some(args) = op.strip_prefix("choice:") {
            let (key, value) = args.rsplit_once(':').ok_or("Select an option")?;
            return self.set_surface_value(
                key,
                json!(value.parse::<usize>().map_err(|_| "Unknown option")?),
            );
        }
        if let Some(action) = op.strip_prefix("tab:") {
            return self.tab_action(action);
        }
        if let Some(action) = op.strip_prefix("button:") {
            return self.button_action(action);
        }
        if let Some(action) = op.strip_prefix("profile:") {
            return self.profile_action(action);
        }
        if op == "cancel-learn" {
            self.tools.surface.learn = None;
            return Ok(());
        }
        if let Some(data) = op.strip_prefix("learn:") {
            let reference = serde_json::from_str(data).map_err(|_| "Invalid parameter")?;
            return self.arm_learn(reference);
        }
        if let Some(args) = op.strip_prefix("put:") {
            let (id, reference): (String, _) =
                serde_json::from_str(args).map_err(|_| "Invalid assignment")?;
            return self.replica_assign(&id, reference);
        }
        if let Some(token) = op.strip_prefix("inspect:") {
            let d = catalogue(&self.doc.project)
                .into_iter()
                .find(|d| format!("{}:{}", d.reference.instance, d.reference.parameter) == token)
                .ok_or("Parameter removed")?;
            return self
                .reveal_parameter(&d.reference, instruments::ParameterDestination::Inspector);
        }
        if let Some(action) = op.strip_prefix("replica:") {
            return self.replica_action(action);
        }
        if let Some(page) = op.strip_prefix("page:") {
            self.cancel_instrument();
            self.tools.surface.learn = None;
            self.scroll.insert(self.nav.focus, 0.);
            self.tools.surface.page = page.parse().map_err(|_| "Invalid page")?;
            return Ok(());
        }
        if op == "toggle" {
            self.cancel_instrument();
            self.tools.surface.learn = None;
            self.scroll.insert(self.nav.focus, 0.);
            self.tools.surface.open = !self.tools.surface.open;
            return Ok(());
        }
        #[cfg(target_os = "windows")]
        if op == "paste" {
            let text = bridge::paste().ok_or("Copy a surface script first")?;
            let mut parsed = surface::parse(&text)?;
            if schema_rs::surface_tabs::load(self.doc.source.as_deref())?.len() > 1
                && let Some(old) = self.surface_stack()?
            {
                parsed.root.reidentify(&mut self.next_surface_id(&old)?);
                parsed.name = old.name;
            }
            return self.save_surface(parsed);
        }
        if op == "generate" {
            let items = catalogue(&self.doc.project);
            let mut s = surface::parse(surface::EXAMPLE)?;
            let template = s.root.find(4).ok_or("Missing slider")?.clone();
            s.root.children.clear();
            let mut next = self.next_surface_id(&s)?;
            for d in items
                .iter()
                .filter(|d| d.writable && values::supported(d))
                .take(6)
            {
                let mut slider = template.clone();
                slider.reidentify(&mut next);
                bind(&mut slider, "Target", json!(d.reference));
                s.root.children.push(slider);
            }
            if s.root.children.is_empty() {
                return Err("Expose a parameter in Inspector first".into());
            }
            return self.save_surface(s);
        }
        let Some(mut stack) = self.surface_stack()? else {
            if op != "create" {
                return Err("Create a surface first".into());
            }
            return self.save_surface(surface::parse(surface::EXAMPLE)?);
        };
        #[cfg(target_os = "windows")]
        if op == "copy" {
            if !bridge::copy_text(&scenic::encode(&stack)?) {
                return Err("Could not copy surface".into());
            }
            self.say("Surface script copied");
            return Ok(());
        }
        if let Some(id) = op.strip_prefix("select:") {
            self.tools.surface.selected =
                Some(id.parse().map_err(|_| "Invalid surface selection")?);
            return Ok(());
        }
        if let Some(rest) = op.strip_prefix("bind:") {
            let (id, key) = rest.split_once(':').ok_or("Missing widget")?;
            let items = catalogue(&self.doc.project);
            if let Some((key, encoded)) = key.split_once(':') {
                let node = stack
                    .root
                    .find_mut(id.parse().map_err(|_| "Invalid widget")?)
                    .ok_or("Missing widget")?;
                let v = serde_json::from_str(encoded).map_err(|_| "Missing target")?;
                let d = surface::descriptor(&items, &v)
                    .filter(|d| d.writable)
                    .ok_or("Parameter unavailable")?;
                if node.behavior == "Button" {
                    return self
                        .setup_button(buttons::Destination::Widget(node.id), d.reference.clone());
                }
                if !values::accepts(node, d) {
                    return Err("Choose a compatible control for this parameter".into());
                }
                play::check_axis(node, key, &d.reference)?;
                if node.properties.get(key) == Some(&v) {
                    return Ok(());
                }
                bind(node, key, v);
                return self.save_surface(stack);
            }
            let widget = stack
                .root
                .find(id.parse().map_err(|_| "Invalid widget")?)
                .ok_or("Missing widget")?;
            self.menu(
                items
                    .iter()
                    .filter(|d| d.writable && values::accepts(widget, d))
                    .map(|d| {
                        (
                            format!("event:surface:bind:{id}:{key}:{}", json!(d.reference)),
                            self.parameter_name(d),
                        )
                    })
                    .collect(),
            );
            return Ok(());
        }
        if op == "wrap" {
            let id = self.tools.surface.selected.ok_or("Choose a widget")?;
            let mut row = surface::parse(surface::EXAMPLE)?.root.children.remove(0);
            row.children.clear();
            row.id = self.next_surface_id(&stack)?;
            let selected = row.id;
            let (container, i) = parent(&mut stack.root, id).ok_or("Choose a widget")?;
            row.children.push(container.children.remove(i));
            container.children.insert(i, row);
            self.save_surface(stack)?;
            self.tools.surface.selected = Some(selected);
            return Ok(());
        }
        if let Some(kind) = op.strip_prefix("add:") {
            let items = catalogue(&self.doc.project);
            let mut targets = items.iter().filter(|d| {
                d.writable && (typed::numeric(d) || (kind == "slider" && values::supported(d)))
            });
            let first = targets
                .next()
                .ok_or("Expose a compatible parameter first")?;
            let example = surface::parse(surface::EXAMPLE)?;
            let mut widget = example
                .root
                .find(match kind {
                    "slider" => 4,
                    "reset" => 6,
                    "xy" => 7,
                    _ => return Err("Unknown widget".into()),
                })
                .ok_or("Widget template missing")?
                .clone();
            if kind == "xy" {
                let second = targets.next().ok_or("Expose two parameters to use XY")?;
                bind(&mut widget, "X", json!(first.reference));
                bind(&mut widget, "Y", json!(second.reference));
            } else {
                bind(&mut widget, "Target", json!(first.reference))
            }
            widget.reidentify(&mut self.next_surface_id(&stack)?);
            let id = widget.id;
            let container = self
                .tools
                .surface
                .selected
                .filter(|id| stack.root.find(*id).is_some_and(|n| !n.children.is_empty()))
                .unwrap_or(stack.root.id);
            stack
                .root
                .find_mut(container)
                .ok_or("Missing container")?
                .children
                .push(widget);
            self.save_surface(stack)?;
            self.tools.surface.selected = Some(id);
            return Ok(());
        }
        let id = self.tools.surface.selected.ok_or("Select a block")?;
        let mut next = self.next_surface_id(&stack)?;
        let (container, i) = parent(&mut stack.root, id).ok_or("Select a surface child")?;
        match op {
            "duplicate" => {
                let mut copy = container.children[i].clone();
                copy.reidentify(&mut next);
                container.children.insert(i + 1, copy);
            }
            "move" => {
                let j = (i + 1) % container.children.len();
                container.children.swap(i, j)
            }
            "delete" => {
                container.children.remove(i);
            }
            "axis" => {
                let n = &mut container.children[i];
                n.behavior = match n.behavior.as_str() {
                    "Row" => "Column",
                    "Column" => "Row",
                    _ => return Err("Select a row or column".into()),
                }
                .into()
            }
            _ => return Err("Unknown surface edit".into()),
        }
        self.save_surface(stack)
    }

    pub(crate) fn parameter_name(&self, d: &schema_rs::parameters::Descriptor) -> String {
        format!("{} · {}", self.parameter_context(d), d.label)
    }
    pub(crate) fn parameter_context(&self, d: &schema_rs::parameters::Descriptor) -> String {
        if surface::gains::is_gain(&d.reference) {
            return "Brightness".into();
        }
        let fixture = self
            .doc
            .project
            .fixtures
            .iter()
            .find(|f| f.id == d.fixture)
            .map_or(d.fixture.as_str(), |f| f.name.as_str());
        format!("{fixture}  L{}", d.layer + 1)
    }

    pub(crate) fn surface_panel(&self, c: &mut Canvas, r: Box2, mut y: f32) -> f32 {
        let two = r.w >= 660.;
        let pages = schema_rs::surface_tabs::load(self.doc.source.as_deref());
        let surface = pages.as_ref().map(|p| p.get(self.tab_index(p)).cloned());
        let scroll = -y;
        // Keep drop targets in reach while a long list scrolls beside them.
        let sticky = two
            && r.h >= 380.
            && (self.tools.surface.page == 1
                || self.tools.surface.page == 0
                    && surface
                        .as_ref()
                        .ok()
                        .and_then(|s| s.as_ref())
                        .is_some_and(|s| surface_height(&s.root) * 0.55 <= r.h - 91.));
        if sticky {
            y = 0.;
        }
        let mut row = |h| {
            let q = r.part(0., y, r.w, h);
            y += h + 5.;
            q
        };
        let page = self.tools.surface.page;
        let bar = row(if r.w < 470. { 30. } else { 34. });
        let back = if r.w < 470. { 64. } else { 102. };
        c.action(
            bar.part(0., 0., back - 5., bar.h),
            "event:surface:toggle",
            "",
            "Inputs",
            WHITE,
        );
        let tabs = bar.part(back, 0., bar.w - back, bar.h);
        for (i, name) in ["Play", "Controller", "Layout"].iter().enumerate() {
            c.btn(
                tabs.part(i as f32 * tabs.w / 3., 0., tabs.w / 3. - 3., tabs.h),
                format!("event:surface:page:{i}"),
                name,
                i == page,
            );
        }
        let stack = match surface {
            Ok(s) => s,
            Err(e) => {
                c.caption(row(32.), e, 12., GOLD);
                return y + 12.;
            }
        };
        if page != 1
            && let Ok(pages) = &pages
            && !pages.is_empty()
        {
            self.tab_strip(c, row(30.), pages);
        }
        let mut items = catalogue(&self.doc.project);
        self.overlay_parameters(&mut items);
        let start = y;
        let left = if two {
            r.w - (r.w * 0.34).clamp(248., 390.) - 18.
        } else {
            r.w
        };
        let mut row = |h| {
            let q = r.part(0., y, left, h);
            y += h + 5.;
            q
        };
        if page == 1 {
            self.profile_bar(c, row(34.));
            let reserve = if two { 0. } else { 94. };
            let grid = (left * 0.65).min(r.h - 213. - reserve).clamp(156., 394.);
            if let Err(e) = self.paint_replica(c, row(grid + 122.), &items) {
                c.caption(row(24.), &e, 12., GOLD)
            }
        } else if let Some(s) = &stack {
            let exposed = items.len();
            if has_gain(&s.root) {
                // Packing a Show clones the project. Resolve it once per document revision.
                let mut cache = self.tools.surface.gains.borrow_mut();
                if cache.as_ref().is_none_or(|(rev, _)| *rev != self.serial) {
                    *cache = self
                        .doc
                        .authored()
                        .ok()
                        .map(|p| (self.serial, surface::gains::catalogue(&p)));
                }
                if let Some((_, gains)) = cache.as_ref() {
                    items.extend(gains.iter().cloned());
                    self.preview_gain_level(&mut items);
                }
            }
            view::paint_widgets(
                Some(&self.doc),
                self.drag.as_ref().map(|d| d.key.as_str()),
                |d| self.parameter_context(d),
                c,
                row(surface_height(&s.root).min(3000.).min(
                    (r.h - if two { 89. } else { 199. })
                        .max(278.)
                        .max(surface_height(&s.root) * 0.55),
                )),
                s,
                &items,
            );
            items.truncate(exposed);
        } else {
            c.section(row(26.), "sliders-horizontal", "New surface", "Local");
            c.btn(
                row(36.),
                "event:surface:tab:brightness",
                "Master and group brightness",
                true,
            );
            if items.iter().any(|d| values::supported(d) && d.writable) {
                c.btn(
                    row(36.),
                    "event:surface:generate",
                    "Build from exposed parameters",
                    true,
                );
            } else {
                c.caption(row(28.), "Expose a parameter to build controls", 12., DIM);
            }
        }

        if page != 1 && stack.is_none() && items.iter().any(|d| d.writable) {
            c.btn(
                row(35.),
                "event:surface:button:new",
                "Create a button…",
                true,
            );
        }
        let bottom = y;
        if two {
            y = start - if sticky { scroll } else { 0. };
        }
        let mut row = |h| {
            let x = if two { left + 18. } else { 0. };
            let q = r.part(x, y, r.w - x, h);
            y += h + 5.;
            q
        };
        if page != 2 {
            if page == 0 && stack.is_none() {
                return bottom + 12.;
            }
            if sticky {
                c.clip(r.part(left + 12., start, r.w - left - 12., r.h - start));
            }
            c.section(row(26.), "sliders-horizontal", "Parameters", "Tap or drag");
            if items.is_empty() {
                c.caption(row(22.), "Inspector → Expose a parameter", 12., DIM)
            }
            for d in &items {
                let q = row(46.);
                let label = self.parameter_name(d);
                let title = d.label.as_str();
                let context = self.parameter_context(d);
                let tone = if d.writable { MINT } else { GOLD };
                let key = format!("instrument:parameter:{}", json!(d.reference));
                let lifted = self.drag.as_ref().is_some_and(|a| a.key == key && a.moved);
                c.outline(
                    q,
                    6.,
                    if lifted {
                        0x183438
                    } else if q.has(c.at) {
                        0x24364a
                    } else {
                        BASE
                    },
                    if lifted { MINT } else { EDGE },
                );
                c.icon(
                    q.at() + p(6., 16.),
                    "grip-vertical",
                    14.,
                    if lifted { MINT } else { MUTED },
                );
                c.caption(q.part(24., 4., q.w - 116., 19.), title, 13., WHITE);
                c.caption(q.part(24., 23., q.w - 106., 18.), &context, 11., DIM);
                if let Some(x) = d.value {
                    c.scalar(q.part(q.w - 95., 0., 61., q.h), x, 13., tone, 3, false);
                } else {
                    c.caption(
                        q.part(q.w - 92., 0., 87., q.h),
                        &typed::display(d, &typed::current(d)),
                        12.,
                        tone,
                    );
                }
                if typed::numeric(d) {
                    c.caption(q.part(q.w - 30., 0., 28., q.h), &d.unit, 11., DIM);
                }
                c.hit(q, key, label);
            }
            if page == 0
                && stack.as_ref().is_some_and(|s| {
                    surface::layout(s, [1., 1.], |_| None)
                        .is_ok_and(|list| list.iter().any(|w| w.node.behavior == "XY Pad"))
                })
            {
                c.caption(row(20.), "XY pad · drop left for X, right for Y", 11., DIM)
            }
            if sticky {
                c.pop();
                return y.max(bottom - scroll) + 12.;
            }
            return y.max(bottom) + 12.;
        }
        #[cfg(target_os = "windows")]
        {
            let q = row(28.);
            if stack.is_some() {
                c.btn(
                    q.part(0., 0., q.w * 0.5 - 2., q.h),
                    "event:surface:copy",
                    "Copy script",
                    false,
                );
            }
            c.btn(
                q.part(q.w * 0.5, 0., q.w * 0.5, q.h),
                "event:surface:paste",
                "Paste script",
                false,
            );
        }
        let Some(stack) = stack else {
            return y.max(bottom) + 12.;
        };
        c.section(row(24.), "paddles", "Edit layout", "Select a block");
        let bar = row(32.);
        for (i, op) in ["slider", "xy", "button"].iter().enumerate() {
            c.btn(
                bar.part(i as f32 * bar.w / 3., 0., bar.w / 3. - 3., bar.h),
                if *op == "button" {
                    "event:surface:button:new".into()
                } else {
                    format!("event:surface:add:{op}")
                },
                ["+ Control", "+ XY", "+ Button"][i],
                false,
            )
        }
        if items.iter().any(buttons::editable) {
            c.btn(
                row(32.),
                "event:surface:button:pair",
                "Add − / + buttons…",
                false,
            )
        }
        if let Some(n) = self
            .tools
            .surface
            .selected
            .and_then(|id| stack.root.find(id))
        {
            if let Ok(button) = surface::button(n)
                && let Some(d) = n
                    .properties
                    .get("Target")
                    .and_then(|v| surface::descriptor(&items, v))
            {
                c.btn(
                    row(32.),
                    format!("event:surface:button:change:{}", n.id),
                    &format!("Action · {}", buttons::label(d, &button)),
                    true,
                );
            }
            for key in ["Target", "X", "Y"] {
                if let Some(v) = n.properties.get(key) {
                    let label = surface::descriptor(&items, v)
                        .map(|d| self.parameter_name(d))
                        .unwrap_or_else(|| "Choose parameter".into());
                    c.btn(
                        row(32.),
                        format!("event:surface:bind:{}:{key}", n.id),
                        &format!("{key} · {label}"),
                        false,
                    );
                }
            }
        }
        let mut todo = vec![(&stack.root, 0.0_f32)];
        while let Some((n, indent)) = todo.pop() {
            let q = row(33.);
            let offset = indent.min(q.w * 0.4);
            let r = q.part(offset, 0., q.w - offset, q.h);
            let selected = self.tools.surface.selected == Some(n.id);
            let label = n
                .properties
                .get("Target")
                .and_then(|v| surface::descriptor(&items, v))
                .map_or_else(
                    || n.behavior.clone(),
                    |d| {
                        format!(
                            "{} · {}",
                            surface::button(n)
                                .map(|b| buttons::label(d, &b))
                                .unwrap_or_else(|_| if n.behavior == "Slider" {
                                    values::label(d).to_string()
                                } else {
                                    n.behavior.clone()
                                }),
                            d.label
                        )
                    },
                );
            c.outline(
                r,
                5.,
                if selected { 0x20403e } else { BASE },
                if selected { MINT } else { EDGE },
            );
            c.caption(
                r.inset(8.),
                &label,
                12.,
                if selected { MINT } else { WHITE },
            );
            c.hit(r, format!("event:surface:select:{}", n.id), label);
            todo.extend(n.children.iter().rev().map(|child| (child, indent + 10.)));
        }
        let Some(n) = self
            .tools
            .surface
            .selected
            .and_then(|id| stack.root.find(id))
            .filter(|n| n.id != stack.root.id)
        else {
            return y.max(bottom) + 12.;
        };
        let axis = if n.children.is_empty() {
            ("wrap", "Wrap in row")
        } else {
            ("axis", "Row / Column")
        };
        for pair in [
            [("duplicate", "Duplicate"), ("move", "Move next")],
            [axis, ("delete", "Delete")],
        ] {
            let q = row(28.);
            for (i, (op, label)) in pair.iter().enumerate() {
                c.btn(
                    q.part(i as f32 * q.w * 0.5, 0., q.w * 0.5 - 3., q.h),
                    format!("event:surface:{op}"),
                    label,
                    false,
                );
            }
        }
        y.max(bottom) + 12.
    }
}
