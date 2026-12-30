use crate::*;
use std::collections::HashMap;
use vello::{kurbo::*, peniko::*, *};
use wgpu::{Device, TextureView};
pub struct Ui {
    renderer: Renderer,
    scene: Scene,
    texture: Option<([u32; 2], TextureView)>,
    fonts: [FontData; 3],
    faces: [rustybuzz::Face<'static>; 3],
    icons: HashMap<String, Vec<BezPath>>,
    symbol: BezPath,
    scale: Affine,
    runs: HashMap<(String, u32, u8), Vec<Glyph>>,
}
fn rgb(c: u32) -> Color {
    Color::from_rgb8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
fn texture(d: &Device, [width, height]: [u32; 2]) -> TextureView {
    d.create_texture(&wgpu::TextureDescriptor {
        label: Some("Overlay"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
    .create_view(&Default::default())
}
impl Ui {
    pub fn new(_: &wgpu::Adapter, g: &Gpu) -> Self {
        const FONTS: [&[u8]; 3] = [
            FACE,
            include_bytes!("../assets/Space-Title.ttf"),
            crate::readout::SEMIBOLD,
        ];
        let svg: HashMap<String, Vec<String>> =
            serde_json::from_str(include_str!("../assets/icons.json")).unwrap();
        Self {
            renderer: Renderer::new(
                &g.device,
                RendererOptions {
                    antialiasing_support: AaSupport::area_only(),
                    ..Default::default()
                },
            )
            .unwrap(),
            scene: Scene::new(),
            texture: None,
            fonts: FONTS.map(|f| FontData::new(Blob::new(std::sync::Arc::new(f)), 0)),
            faces: FONTS.map(|f| rustybuzz::Face::from_slice(f, 0).unwrap()),
            icons: svg
                .into_iter()
                .map(|(k, v)| (k, v.iter().map(|d| BezPath::from_svg(d).unwrap()).collect()))
                .collect(),
            symbol: BezPath::from_svg(
                include_str!("../assets/schema-symbol.svg")
                    .split_once(" d=\"")
                    .unwrap()
                    .1
                    .split('"')
                    .next()
                    .unwrap(),
            )
            .expect("Studio symbol path"),
            scale: Affine::IDENTITY,
            runs: HashMap::new(),
        }
    }
    pub fn button(&mut self, _: P, _: bool) -> bool {
        false
    }
    pub fn draw(&mut self, g: &Gpu, view: &TextureView, s: &mut Studio) {
        let screen = p(g.config.width as f32, g.config.height as f32);
        let raster = (screen * s.display.ink).round().max(P::ONE);
        let [width, height] = [raster.x as u32, raster.y as u32];
        let size = [width, height];
        if self.texture.as_ref().map(|t| t.0) != Some(size) {
            self.texture = Some((size, texture(&g.device, size)))
        }
        self.scene.reset();
        self.scale =
            Affine::scale_non_uniform((raster.x / s.size.x) as f64, (raster.y / s.size.y) as f64);
        if self.runs.len() > 3000 {
            self.runs.clear()
        }
        let base = self.scale;
        for op in &s.canvas.ops {
            match op {
                crate::drawing::Shape::Gradient(r, radius, gradient) => self.scene.fill(
                    Fill::NonZero,
                    self.scale,
                    gradient.as_ref(),
                    None,
                    &RoundedRect::new(
                        r.x as f64,
                        r.y as f64,
                        r.end().x as f64,
                        r.end().y as f64,
                        *radius as f64,
                    ),
                ),
                crate::drawing::Shape::Graphic(pos, ratio, brush) => self.scene.draw_image(
                    brush,
                    self.scale
                        * Affine::translate((pos.x as f64, pos.y as f64))
                        * Affine::scale(*ratio as f64),
                ),
                crate::drawing::Shape::Fill(r, d, c) => self.rect(r.at(), r.size(), *d, *c),
                crate::drawing::Shape::Line(a, b, w, c) => self.line(*a, *b, *w, *c),
                crate::drawing::Shape::Text(pos, t, h, c, weight) => {
                    self.text(*pos, t, *h, *c, *weight)
                }
                crate::drawing::Shape::Readout(pos, t, h, c, bold) => {
                    self.scene
                        .draw_glyphs(&self.fonts[if *bold { 2 } else { 0 }])
                        .hint(true)
                        .font_size(*h)
                        .transform(self.scale * Affine::translate((pos.x as f64, pos.y as f64)))
                        .brush(rgb(*c))
                        .draw(Fill::NonZero, crate::readout::glyphs(t, *h, *bold));
                }
                crate::drawing::Shape::Icon(q, key, h, color) => {
                    if let Some(parts) = self.icons.get(*key) {
                        for path in parts {
                            self.scene.stroke(
                                &Stroke::new(1.9)
                                    .with_caps(Cap::Round)
                                    .with_join(Join::Round),
                                self.scale
                                    * Affine::translate((q.x as f64, q.y as f64))
                                    * Affine::scale(*h as f64 / 24.),
                                rgb(*color),
                                None,
                                path,
                            )
                        }
                    }
                }
                crate::drawing::Shape::Cut(path) => {
                    self.scene
                        .push_clip_layer(Fill::NonZero, self.scale, path.as_ref())
                }
                crate::drawing::Shape::Curve(path, color, width) => {
                    if *width == 0. {
                        self.scene.fill(
                            Fill::NonZero,
                            self.scale,
                            rgb(*color),
                            None,
                            path.as_ref(),
                        );
                    } else {
                        self.scene.stroke(
                            &Stroke::new(*width as f64)
                                .with_caps(Cap::Round)
                                .with_join(Join::Round),
                            self.scale,
                            rgb(*color),
                            None,
                            path.as_ref(),
                        );
                    }
                }
                crate::drawing::Shape::Clip(q) => self.scene.push_clip_layer(
                    Fill::NonZero,
                    self.scale,
                    &Rect::new(
                        q.x as f64,
                        q.y as f64,
                        (q.x + q.w) as f64,
                        (q.y + q.h) as f64,
                    ),
                ),
                crate::drawing::Shape::Fade(q, alpha, shift) => {
                    self.scale = base * Affine::translate((shift.x as f64, shift.y as f64));
                    self.scene.push_layer(
                        Fill::NonZero,
                        Mix::Normal,
                        *alpha,
                        self.scale,
                        &Rect::new(q.x as f64, q.y as f64, q.end().x as f64, q.end().y as f64),
                    );
                }
                crate::drawing::Shape::Pop => self.scene.pop_layer(),
                crate::drawing::Shape::Rotate(pos, a) => {
                    self.scale =
                        base * Affine::rotate_about(*a as f64, (pos.x as f64, pos.y as f64))
                }
                crate::drawing::Shape::Reset => self.scale = base,
            }
        }
        let logo_at = p(13., 9.);
        let covered = s
            .selector
            .as_ref()
            .is_some_and(|m| m.bounds.has(logo_at + p(38., 38.)))
            || crate::phone::compact(s.size)
                && s.canvas
                    .hits
                    .iter()
                    .any(|h| h.key == "body" && h.r.x < 51. && h.r.y < 47.);
        if !covered {
            // Keep the canonical 544-unit padded viewBox at any DPI.
            self.scene.stroke(
                &Stroke::new(22.).with_join(Join::Round),
                base * Affine::translate((logo_at.x as f64, logo_at.y as f64))
                    * Affine::scale(38. / 544.)
                    * Affine::translate((16., 16.)),
                rgb(MINT),
                None,
                &self.symbol,
            );
        }
        let dst = &self.texture.as_ref().unwrap().1;
        self.renderer
            .render_to_texture(
                &g.device,
                &g.queue,
                &self.scene,
                dst,
                &RenderParams {
                    width,
                    height,
                    base_color: Color::TRANSPARENT,
                    antialiasing_method: AaConfig::Area,
                },
            )
            .unwrap();
        g.display(view, Some(dst), P::ZERO, screen, false);
    }
}
impl Ink for Ui {
    fn rect(&mut self, q: P, s: P, r: f32, c: u32) {
        if s.min_element() <= 0. {
            return;
        }
        self.scene.fill(
            Fill::NonZero,
            self.scale,
            rgb(c),
            None,
            &RoundedRect::new(
                q.x as f64,
                q.y as f64,
                (q.x + s.x) as f64,
                (q.y + s.y) as f64,
                r as f64,
            ),
        )
    }
    fn line(&mut self, a: P, b: P, w: f32, c: u32) {
        self.scene.stroke(
            &Stroke::new(w as f64).with_caps(Cap::Round),
            self.scale,
            rgb(c),
            None,
            &Line::new((a.x as f64, a.y as f64), (b.x as f64, b.y as f64)),
        )
    }
    fn text(&mut self, q: P, t: &str, h: f32, c: u32, weight: u8) {
        let face = &self.faces[weight as usize];
        let glyphs = self
            .runs
            .entry((t.to_string(), h.to_bits(), weight))
            .or_insert_with(|| {
                let mut buf = rustybuzz::UnicodeBuffer::new();
                buf.push_str(t);
                buf.guess_segment_properties();
                let run = rustybuzz::shape(face, &[], buf);
                let factor = h / face.units_per_em() as f32;
                let mut x = 0;
                run.glyph_infos()
                    .iter()
                    .zip(run.glyph_positions())
                    .map(|(info, d)| {
                        let g = Glyph {
                            id: info.glyph_id,
                            x: (x + d.x_offset) as f32 * factor,
                            y: h * 0.92 - d.y_offset as f32 * factor,
                        };
                        x += d.x_advance;
                        g
                    })
                    .collect()
            });
        self.scene
            .draw_glyphs(&self.fonts[weight as usize])
            .hint(true)
            .font_size(h)
            .transform(self.scale * Affine::translate((q.x as f64, q.y as f64)))
            .brush(rgb(c))
            .draw(Fill::NonZero, glyphs.iter().copied());
    }
}
