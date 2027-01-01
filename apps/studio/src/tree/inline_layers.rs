use super::*;

/// Solo and overview each retain a camera for both driver display modes.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct LayerBoard {
    pub enabled: bool,
    camera: (P, f32),
    drivers: (P, f32),
}

impl Default for LayerBoard {
    fn default() -> Self {
        Self {
            enabled: false,
            camera: (P::ZERO, 1.),
            drivers: (P::ZERO, 1.),
        }
    }
}

impl LayerBoard {
    pub fn toggle(
        &mut self,
        pan: &mut P,
        zoom: &mut f32,
        other: &mut (P, f32),
        inline_drivers: bool,
    ) {
        self.enabled = !self.enabled;
        let (current, hidden) = if inline_drivers {
            (&mut self.drivers, &mut self.camera)
        } else {
            (&mut self.camera, &mut self.drivers)
        };
        std::mem::swap(pan, &mut current.0);
        std::mem::swap(zoom, &mut current.1);
        std::mem::swap(other, hidden);
    }
}

pub(super) struct Column {
    pub grid: Grid,
    pub area: Box2,
    pub root: P,
    pub scale: f32,
}

pub(crate) fn layer_action(key: &str) -> &str {
    key.strip_prefix("layerhit:")
        .and_then(|s| s.split_once(':'))
        .map_or(key, |(_, k)| k)
}

impl Studio {
    /// Resolve before dispatch so down, drag, inline fields and keyboard activation
    /// all use the ordinary Stack paths, even when the two roots have the same ID.
    pub(crate) fn resolve_layer_hit<'a>(&mut self, key: &'a str) -> Result<&'a str, String> {
        let (index, action) = key
            .strip_prefix("layerhit:")
            .and_then(|s| s.split_once(':'))
            .ok_or("Invalid layer")?;
        let index = index.parse::<usize>().map_err(|_| "Invalid layer")?;
        if !self.layer_board.enabled || self.doc.layers().get(index).is_none_or(Option::is_none) {
            return Err("Layer unavailable".into());
        }
        if index != self.doc.layer {
            self.focus_stack_layer(index);
        }
        Ok(action)
    }

    pub(crate) fn focus_stack_layer(&mut self, index: usize) {
        self.doc.switch(self.doc.fixture.clone(), index);
        self.layer_pages.clear();
        self.folded.clear();
        self.edited = None;
        self.last_click.1.clear();
        self.show_quick(false);
        if !self.layer_board.enabled {
            self.pan = P::ZERO;
            self.other_view.0 = P::ZERO;
        } else {
            // A tap can finish between frames. Use the sockets actually drawn on
            // this layer until the next layout pass rebuilds the active targets.
            let panes: Vec<_> = self
                .motions
                .keys()
                .copied()
                .filter(|&p| self.view_scope(p) == self.active)
                .collect();
            self.slots.retain(|t| !panes.contains(&t.pane));
            for pane in panes {
                if let Some(targets) = self
                    .motions
                    .get_mut(&pane)
                    .and_then(|m| m.layer_targets.remove(&index))
                {
                    self.slots.extend(targets);
                }
            }
            // A layer selected in the strip may be outside a zoomed viewport.
            if self
                .slots
                .iter()
                .all(|t| self.view_scope(t.pane) != self.active)
            {
                self.pan = P::ZERO;
                self.zoom = 1.;
            }
        }
        self.publish(false);
    }

    pub(super) fn draw_inline_layers(
        &mut self,
        c: &mut Canvas,
        r: Box2,
        pane: u32,
        motion: &mut motion::Motion,
        lift: bool,
    ) -> Option<Column> {
        if !self.layer_board.enabled || (self.layout.phone.handheld && phone::compact(self.size)) {
            return None;
        }
        let active = self.doc.layer;
        let empty = BTreeSet::new();
        let mut columns = Vec::new();
        let (mut width, mut height) = (0., 1.0_f32);
        for i in 0..self.doc.layers().len().max(active + 1) {
            let (node, folded) = if i == active {
                (self.visible_root(), &self.folded)
            } else if let Some(Some(stack)) = self.doc.layers().get(i) {
                (Some(&stack.root), &empty)
            } else {
                continue;
            };
            let grid = node
                .map(|n| Grid::new(n, folded, self.inline_drivers))
                .unwrap_or_default();
            let (w, h) = node.map_or((1., 1.), |n| {
                let s = grid.span(n);
                (s.w, s.h)
            });
            width += w;
            height = height.max(h);
            columns.push((i, w, grid));
        }
        let gap = 0.24;
        width += (columns.len() - 1) as f32 * gap;
        let header = if r.h >= 210. { 23. } else { 0. };
        let (top, bottom) = stack_margins(r);
        let pitch = self.grid_cell(1., 1.);
        let scale = scale_for(r, width, height, self.zoom, true, pitch)
            .min(self.zoom * ((r.h - top - bottom - header * 2.) / (height * pitch.y)).max(0.01));
        self.fit_scale = scale / self.zoom;
        let [unit, rh] = self.grid_cell(scale, self.zoom).to_array();
        let mut a = origin(r, self.pan, width, height, unit, rh);
        let mut selected = None;
        // Project data, evaluation, selection history and the camera are shared.
        // Only switch the read cursor while drawing the other trees.
        let route = std::mem::take(&mut self.doc.route);
        let selection = std::mem::replace(&mut self.doc.selection, 0);
        let drag = self.drag.take();
        let edited = self.edited.take();
        let focus = std::mem::take(&mut c.focus);
        for (i, w, grid) in columns {
            let root = a;
            a.x += (w + gap) * unit;
            let area = rect(
                root.x - gap * unit * 0.45,
                r.y + header,
                (w + gap * 0.9) * unit,
                (r.h - header - 38.).max(1.),
            );
            self.doc.layer = i;
            let stack = self.doc.stack();
            let tone = if stack.is_some_and(|s| !s.enabled) {
                GOLD
            } else if i == active {
                MINT
            } else {
                DIM
            };
            if header > 0. && area.intersects(r) {
                let bar = rect(area.x, r.y, area.w, header);
                let name = stack.map_or("Empty", |s| s.name.as_str());
                let label = format!("L{}  ·  {name}", i + 1);
                c.fill(bar, 3., if i == active { 0x183735 } else { 0x192334 });
                c.line(
                    bar.at() + p(0., header - 1.),
                    bar.end() - p(0., 1.),
                    1.,
                    tone,
                );
                let title = if bar.w < 74. {
                    format!("L{}", i + 1)
                } else {
                    label.clone()
                };
                c.label(
                    bar.part(5., 0., (bar.w - 10.).max(0.), header),
                    &title,
                    11.5,
                    tone,
                );
                c.hit(bar, format!("stacklayer:{i}"), label);
            }
            if i == active {
                selected = Some(Column {
                    area,
                    root,
                    scale,
                    grid,
                });
                continue;
            }
            if !area.intersects(r) {
                continue;
            }
            let Some(stack) = stack else { continue };
            let n = &stack.root;
            motion.layer_scope(i);
            let first = c.hits.len();
            c.clip(area);
            let mut tree = Tree {
                references: self.doc.stack_references(i).collect(),
                review: None,
                grid: &grid,
                carried: None,
                folded: &empty,
                s: self,
                pane,
                unit,
                h: rh,
                targets: vec![],
                drag: lift,
                targets_only: false,
                area: area.crop(r),
            };
            tree.paint(c, root, n, None, motion);
            if !lift {
                let body = motion
                    .position(n.id)
                    .unwrap_or_else(|| block_bounds(rect(root.x, root.y, w * unit, rh), self.zoom));
                motion.attachment(c, n.id, false, self.time, |c| {
                    self.draw_destination(c, area, body, n)
                });
                if drag.is_none() {
                    self.connection_spots(c, &tree.targets);
                }
                motion.layer_targets.insert(i, tree.targets);
            }
            c.pop();
            for hit in &mut c.hits[first..] {
                hit.key = format!("layerhit:{i}:{}", hit.key);
                hit.label = format!("L{} · {}", i + 1, hit.label);
            }
        }
        c.focus = focus;
        self.doc.layer = active;
        self.doc.selection = selection;
        self.doc.route = route;
        self.drag = drag;
        self.edited = edited;
        motion.layer_scope(active);
        selected
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn duplicate_layers() -> Studio {
        let mut s = Studio::new();
        s.action("outer");
        s.reduced = true;
        s.layout.maximized = Some(4);
        s.doc.layers_mut()[1] = s.doc.stack().cloned();
        s
    }

    #[test]
    fn inline_layers_route_duplicate_ids_to_the_clicked_stack() {
        let mut s = duplicate_layers();
        let size = p(1440., 900.);
        let before = json!(s.doc.project);
        let id = s.doc.stack().unwrap().root.id;
        s.action("inlinelayers");
        s.action("drivers");
        s.frame(size);
        let area = |key: &str| s.canvas.hits.iter().find(|h| h.key == key).unwrap().r;
        let left = area(&format!("block:{id}"));
        let right = area(&format!("layerhit:1:block:{id}"));
        assert!(left.end().x < right.x);
        assert_eq!(left.y, right.y);
        let q = right.center();
        s.down(q, false);
        s.up(q);
        s.frame(size);
        assert_eq!((s.doc.layer, s.doc.selection), (1, id));
        assert_eq!(before, json!(s.doc.project));
        assert!(s.undo.is_empty());
        s.action("bypass");
        assert_ne!(json!(s.doc.layers()[0]), json!(s.doc.layers()[1]));
        s.action("undo");
        assert_eq!(before, json!(s.doc.project));
    }

    #[test]
    fn inline_layers_touch_opens_the_neighbor_socket_without_an_intervening_frame() {
        use winit::event::TouchPhase::{Ended, Started};
        let mut s = duplicate_layers();
        s.action("inlinelayers");
        s.frame(p(390., 844.));
        let h = s
            .canvas
            .hits
            .iter()
            .find(|h| {
                h.key.starts_with("layerhit:1:socket:")
                    && s.canvas.find(h.r.center()).is_some_and(|a| a.key == h.key)
            })
            .unwrap();
        let q = h.r.center();
        let socket = layer_action(&h.key).to_owned();
        let mut touch = crate::touch::Contacts::default();
        touch.contact(&mut s, 12, Started, q, 0.);
        touch.contact(&mut s, 12, Ended, q, 0.1);
        assert_eq!(s.doc.layer, 1);
        s.frame(s.size);
        assert_eq!(s.picker.as_ref().unwrap().target.socket_key(), socket);
        assert!(s.undo.is_empty());
    }

    #[test]
    fn inline_layers_pin_is_independent_and_driver_routes_follow_the_hit() {
        let mut s = duplicate_layers();
        s.layout.maximized = None;
        s.frame(p(1740., 1000.));
        s.pin_view(4, true).unwrap();
        s.activate_view(4);
        s.action("inlinelayers");
        s.action("drivers");
        s.frame(s.size);
        let hit = s
            .canvas
            .hits
            .iter()
            .find(|h| h.pane == 4 && h.key == "layerhit:1:block:3")
            .unwrap()
            .clone();
        s.invoke(&hit.key);
        assert_eq!((s.doc.layer, s.doc.selection), (1, 3));
        assert!(!s.doc.route.is_empty());
        s.activate_view(0);
        assert!(!s.layer_board.enabled);
        assert_eq!(s.doc.layer, 0);
        s.activate_view(4);
        assert!(s.layer_board.enabled && s.inline_drivers);
        assert_eq!(s.doc.layer, 1);
    }

    #[test]
    fn inline_layers_preserve_cameras_and_include_only_the_selected_empty_slot() {
        let mut s = duplicate_layers();
        s.pan = p(24., 31.);
        s.zoom = 1.8;
        s.action("inlinelayers");
        assert_eq!(s.pan, P::ZERO);
        s.action("stacklayer:2");
        s.frame(p(1440., 900.));
        assert!(
            s.canvas
                .hits
                .iter()
                .any(|h| h.key.starts_with("layerhit:0:block:"))
        );
        assert!(
            s.canvas
                .hits
                .iter()
                .any(|h| h.key.starts_with("layerhit:1:block:"))
        );
        let empty = s.slots.iter().find(|t| t.receiver.is_none()).unwrap();
        assert!(empty.zone.w < s.stack_area.w / 2.);
        s.action("inlinelayers");
        assert_eq!((s.pan, s.zoom), (p(24., 31.), 1.8));
    }
}
