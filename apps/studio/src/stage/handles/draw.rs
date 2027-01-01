use super::*;

struct Overlay<'a> {
    bounds: Box2,
    m: Mat4,
    subject: &'a Subject<'a>,
    canvas: &'a mut Canvas,
    touch: bool,
}

impl Overlay<'_> {
    fn screen(&self, world: V) -> Option<P> {
        project(self.m, world, self.bounds.size()).map(|a| a + self.bounds.at())
    }
    fn line(&mut self, a: V, b: V, tone: u32) {
        if let (Some(a), Some(b)) = (self.screen(a), self.screen(b)) {
            self.canvas.line(a, b, 1.25, tone);
        }
    }
    // Short leaders disambiguate coincident tangents without obscuring
    // the clickable source marker or the existing XYZ gizmo.
    fn knob(&mut self, at: P, tag: &str, label: &str, tone: u32) {
        let radius = if self.touch { 22. } else { 16. };
        let width = if label.len() > 3 { 76. } else { radius * 2. };
        let bounds = self.bounds;
        let spot = |pos: P| rect(pos.x - width * 0.5, pos.y - radius, width, radius * 2.);
        let Some(center) = std::iter::once(at)
            .chain([44., 78., 112.].into_iter().flat_map(|r| {
                (0..8).map(move |i| {
                    let (s, c) = (std::f32::consts::FRAC_PI_4 * i as f32).sin_cos();
                    at + p(c, s) * r
                })
            }))
            .find(|q| {
                let hit = spot(*q);
                bounds.has(hit.at())
                    && bounds.has(hit.end())
                    && !self
                        .canvas
                        .hits
                        .iter()
                        .rev()
                        .take_while(|h| h.key != "orbit")
                        .any(|h| {
                            (h.key.starts_with("spatial:")
                                || h.key.starts_with("builder:axis:")
                                || h.key.starts_with("gizmo:")
                                || h.key.starts_with("fixturepick:")
                                || h.key.starts_with("builder:drag:light:")
                                || h.key.starts_with("builder:drag:draft:")
                                    && h.key.contains(":light:"))
                                && hit.has(h.r.center())
                        })
            })
        else {
            return;
        };
        let key = self.subject.key(tag);
        let hit = spot(center);
        let active = hit.has(self.canvas.at);
        if center != at {
            self.canvas.line(at, center, 1., tone);
            self.canvas.dot(at, 3., tone);
        }
        let w = if label.len() > 3 { 72. } else { 24. };
        let face = rect(center.x - w / 2., center.y - 12., w, 24.);
        self.canvas.outline(
            face,
            if w > 24. { 7. } else { 12. },
            if active { HOVER } else { BASE },
            tone,
        );
        self.canvas
            .caption(face.part(6., 0., w - 7., 24.), label, 11.5, tone);
        let title = match tag {
            "move" => "Move emitter path",
            "range" => "Drag horizontally to set radius",
            "angle" => "Drag horizontally to set beam angle",
            _ => "Move Bézier point",
        };
        self.canvas.hit(hit, key, format!("{title} · {label}"));
    }
    fn path(&mut self, path: Path) {
        if path.curve && !path.points.iter().all(|&a| a == path.points[0]) {
            self.line(path.points[0], path.points[1], 0x57897d);
            self.line(path.points[2], path.points[3], 0x57897d);
            let mut prev = path.points[0];
            for i in 1..=32 {
                let pt = path.at(i as f32 / 32.);
                self.line(prev, pt, MINT);
                prev = pt;
            }
            for i in 0..4 {
                if let Some(at) = self.screen(path.points[i]) {
                    self.knob(
                        at,
                        TAG[i],
                        POINT[i],
                        if i == 0 || i == 3 { MINT } else { BLUE },
                    );
                }
            }
        }
        if let Some(at) = self.screen(path.at(0.5)) {
            self.knob(at, "move", "↔", GOLD);
        }
    }
    fn sphere(&mut self, center: V, radius: f64, mapped: bool) {
        let Some(at) = self.screen(center) else {
            return;
        };
        let pixels =
            super::super::markers::pixels_per_m(self.m, center, self.bounds) * radius as f32;
        if pixels <= self.bounds.size().length() * 1.75 {
            for (i, j) in [(V::X, V::Y), (V::Y, V::Z), (V::Z, V::X)] {
                let mut prev = center + i * radius as f32;
                for k in 1..=48 {
                    let (s, c) = (std::f32::consts::TAU * k as f32 / 48.).sin_cos();
                    let point = center + (i * c + j * s) * radius as f32;
                    self.line(prev, point, 0x46797a);
                    prev = point;
                }
            }
        }
        let bounds = self.bounds;
        if !bounds.has(at) || bounds.w < 128. {
            return;
        }
        let sign = if at.x > bounds.center().x { -1. } else { 1. };
        let point = p(
            (at.x + sign * pixels.max(44.)).clamp(bounds.x + 42., bounds.end().x - 42.),
            at.y,
        );
        self.canvas.line(at, point, 1., MINT);
        self.knob(
            point,
            "range",
            &format!("{} {:.1} m", if mapped { "End" } else { "R" }, radius),
            MINT,
        );
    }
}

impl Studio {
    fn spatial_preview(&self, pane: u32, r: Box2) -> Option<Change> {
        let drag = self
            .drag
            .as_ref()
            .filter(|d| d.pane == pane && d.moved && d.key.starts_with("spatial:"))?;
        self.spatial_subject()?.change(drag, self.at, r)
    }
    pub(in crate::stage) fn beam_drag_angle(&self, pane: u32, r: Box2) -> Option<f32> {
        match self.spatial_preview(pane, r) {
            Some(Change::Angle(value)) => Some(value as f32),
            _ => None,
        }
    }
    pub(crate) fn paint_spatial_handles(
        &self,
        c: &mut Canvas,
        r: Box2,
        m: Mat4,
        rim: Option<(P, f32)>,
    ) {
        let Some(subject) = self.spatial_subject() else {
            return;
        };
        let preview = self.spatial_preview(c.pane, r);
        c.clip(r);
        let mut display = Overlay {
            bounds: r,
            m,
            subject: &subject,
            canvas: c,
            touch: self.touch_input || phone::compact(self.size),
        };
        if let Some(root) = subject.root().filter(|_| self.stage_layers.helpers()) {
            let path = match preview {
                Some(Change::Points(path)) => Some(path),
                _ => Path::read(root),
            };
            let seed = path.map(|p| p.points[0]).or_else(|| {
                self.rig
                    .emitters
                    .iter()
                    .find(|e| e.fixture == subject.id && e.node == root.id)
                    .map(|e| V::from_array(e.position.map(|x| x as f32)))
            });
            let range = match preview {
                Some(Change::Radius(v)) => Some(v),
                _ => radius(root),
            };
            if let (Some(center), Some(rad)) = (seed, range) {
                display.sphere(center, rad, root.drivers.contains_key("Range"));
            }
            if let Some(path) = path {
                display.path(path)
            }
        } else if let Some((point, angle)) =
            rim.filter(|_| self.stage_layers.lamps() && subject.id == self.doc.fixture)
        {
            display.knob(point, "angle", &format!("↔ {angle:.1}°"), MINT);
        }
        c.pop();
    }
}
