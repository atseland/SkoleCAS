//! Tegnelisten som piksler. Rasteriseringen skjer i Rust med medfølgende skrifter, så bildene blir
//! like på alle plattformer. Formene følger [`crate::svg`] ledd for ledd.

use crate::contract::{KNOB_PX, POINT_LABEL_PX, SLIDER_PX};
use epaint_default_fonts::{HACK_REGULAR, NOTO_EMOJI_REGULAR, UBUNTU_LIGHT};
use skolecas_geo::PointStyle;
use tiny_skia::{
    Color, FillRule, LineJoin, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke,
    StrokeDash, Transform,
};
use ttf_parser::{Face, GlyphId, OutlineBuilder};

use crate::{DrawItem, DrawList, Style, Viewport, svg};

/// Bredden på den hvite randen rundt tekst.
const HALO_PX: f32 = 3.0;

const WHITE: (u8, u8, u8) = (255, 255, 255);

/// `#rgb` eller `#rrggbb`.
fn rgb(name: &str) -> (u8, u8, u8) {
    let digits = svg::color(name).trim_start_matches('#');
    let value = u32::from_str_radix(digits, 16).ok();
    match (digits.len(), value) {
        (6, Some(v)) => ((v >> 16) as u8, (v >> 8) as u8, v as u8),
        (3, Some(v)) => {
            let wide = |n: u32| ((n & 0xf) * 17) as u8;
            (wide(v >> 8), wide(v >> 4), wide(v))
        }
        // Kan ikke skje: [`svg::color`] gir alltid en farge med tre eller seks sifre.
        _ => rgb(svg::INK),
    }
}

fn paint((r, g, b): (u8, u8, u8), opacity: f64) -> Paint<'static> {
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.set_color_rgba8(r, g, b, (opacity.clamp(0.0, 1.0) * 255.0).round() as u8);
    paint
}

/// Skriftene, i den rekkefølgen tegnene søkes.
struct Fonts(Vec<Face<'static>>);

impl Fonts {
    fn new() -> Fonts {
        let faces = [UBUNTU_LIGHT, HACK_REGULAR, NOTO_EMOJI_REGULAR];
        Fonts(faces.iter().filter_map(|data| Face::parse(data, 0).ok()).collect())
    }

    fn glyph(&self, c: char) -> Option<(&Face<'static>, GlyphId)> {
        self.0.iter().find_map(|face| face.glyph_index(c).map(|id| (face, id)))
    }
}

/// Omrisset av en bokstav, flyttet til grunnlinjen i `(x, y)`. Skriftens y-akse peker opp.
struct Outline<'a> {
    path: &'a mut PathBuilder,
    x: f32,
    y: f32,
    scale: f32,
}

impl Outline<'_> {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.scale, self.y - y * self.scale)
    }
}

impl OutlineBuilder for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.path.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.path.line_to(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let ((x1, y1), (x, y)) = (self.at(x1, y1), self.at(x, y));
        self.path.quad_to(x1, y1, x, y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let ((x1, y1), (x2, y2), (x, y)) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
        self.path.cubic_to(x1, y1, x2, y2, x, y);
    }

    fn close(&mut self) {
        self.path.close();
    }
}

/// Koordinat i bildet. Verdier langt utenfor klippes.
fn finite(v: f64) -> f32 {
    if v.is_finite() { v.clamp(-1e6, 1e6) as f32 } else { 0.0 }
}

struct Canvas<'a> {
    vp: &'a Viewport,
    pixmap: Pixmap,
    scale: Transform,
    fonts: &'a Fonts,
}

impl Canvas<'_> {
    fn at(&self, [x, y]: [f64; 2]) -> (f64, f64) {
        let vp = self.vp;
        (
            (x - vp.xmin) / (vp.xmax - vp.xmin) * vp.width_px,
            (vp.ymax - y) / (vp.ymax - vp.ymin) * vp.height_px,
        )
    }

    fn add_path(&self, builder: &mut PathBuilder, points: &[[f64; 2]], closed: bool) {
        for (i, p) in points.iter().enumerate() {
            let (x, y) = self.at(*p);
            if i == 0 {
                builder.move_to(finite(x), finite(y));
            } else {
                builder.line_to(finite(x), finite(y));
            }
        }
        if closed && !points.is_empty() {
            builder.close();
        }
    }

    fn path(&self, points: &[[f64; 2]], closed: bool) -> Option<Path> {
        let mut builder = PathBuilder::new();
        self.add_path(&mut builder, points, closed);
        builder.finish()
    }

    fn fill(&mut self, path: &Path, color: (u8, u8, u8), opacity: f64) {
        self.pixmap.fill_path(path, &paint(color, opacity), FillRule::Winding, self.scale, None);
    }

    fn line(&mut self, path: &Path, color: (u8, u8, u8), stroke: &Stroke) {
        self.pixmap.stroke_path(path, &paint(color, 1.0), stroke, self.scale, None);
    }

    /// Fyll og strek etter objektets stil.
    fn shape(&mut self, path: &Path, style: &Style, filled: bool, opacity_scale: f64) {
        let color = rgb(&style.color);
        if filled && style.fill_opacity > 0.0 {
            self.fill(path, color, f64::from(style.fill_opacity) * opacity_scale);
        }
        if style.width > 0.0 {
            let dash = style.dash.as_ref().and_then(|d| {
                // Et oddetall lengder gjentas, som i SVG.
                let mut list = d.clone();
                if list.len() % 2 == 1 {
                    list.extend_from_slice(d);
                }
                StrokeDash::new(list, 0.0)
            });
            let stroke = Stroke {
                width: style.width,
                line_join: LineJoin::Round,
                dash,
                ..Stroke::default()
            };
            self.line(path, color, &stroke);
        }
    }

    fn circle(&self, x: f64, y: f64, r: f64) -> Option<Path> {
        PathBuilder::from_circle(finite(x), finite(y), finite(r))
    }

    fn text(&mut self, (x, y): (f64, f64), content: &str, size: f64, color: &str) {
        let mut builder = PathBuilder::new();
        let mut pen = finite(x);
        for c in content.chars().map(|c| if matches!(c, '\t' | '\n') { ' ' } else { c }) {
            let Some((face, glyph)) = self.fonts.glyph(c) else { continue };
            let scale = finite(size) / f32::from(face.units_per_em());
            let mut outline = Outline { path: &mut builder, x: pen, y: finite(y), scale };
            face.outline_glyph(glyph, &mut outline);
            pen += f32::from(face.glyph_hor_advance(glyph).unwrap_or(0)) * scale;
        }
        let Some(path) = builder.finish() else { return };
        let halo = Stroke { width: HALO_PX, line_join: LineJoin::Round, ..Stroke::default() };
        self.line(&path, WHITE, &halo);
        self.fill(&path, rgb(color), 1.0);
    }

    fn point(&mut self, shape: PointStyle, pos: [f64; 2], style: &Style) {
        let (x, y) = self.at(pos);
        let r = f64::from(style.point_size) / 2.0;
        let color = rgb(&style.color);
        let polygon = |corners: &[(f64, f64)]| {
            let mut builder = PathBuilder::new();
            for (i, (dx, dy)) in corners.iter().enumerate() {
                let (px, py) = (finite(x + dx), finite(y + dy));
                if i == 0 {
                    builder.move_to(px, py);
                } else {
                    builder.line_to(px, py);
                }
            }
            builder.close();
            builder.finish()
        };
        let two = Stroke { width: 2.0, ..Stroke::default() };
        match shape {
            PointStyle::Dot => {
                if let Some(p) = self.circle(x, y, r) {
                    self.fill(&p, color, 1.0);
                }
            }
            PointStyle::Ring => {
                if let Some(p) = self.circle(x, y, r) {
                    self.fill(&p, WHITE, 1.0);
                    self.line(&p, color, &two);
                }
            }
            PointStyle::Cross => {
                let mut builder = PathBuilder::new();
                builder.move_to(finite(x - r), finite(y - r));
                builder.line_to(finite(x + r), finite(y + r));
                builder.move_to(finite(x - r), finite(y + r));
                builder.line_to(finite(x + r), finite(y - r));
                if let Some(p) = builder.finish() {
                    self.line(&p, color, &two);
                }
            }
            PointStyle::Square => {
                if let Some(p) = polygon(&[(-r, -r), (r, -r), (r, r), (-r, r)]) {
                    self.fill(&p, color, 1.0);
                }
            }
            PointStyle::Diamond => {
                let s = 1.3 * r;
                if let Some(p) = polygon(&[(0.0, -s), (s, 0.0), (0.0, s), (-s, 0.0)]) {
                    self.fill(&p, color, 1.0);
                }
            }
        }
    }

    fn point_label(&mut self, pos: [f64; 2], style: &Style, label: Option<&str>) {
        if let Some(label) = label {
            let (x, y) = self.at(pos);
            let r = f64::from(style.point_size) / 2.0;
            self.text((x + r + 3.0, y - r - 3.0), label, POINT_LABEL_PX, &style.color);
        }
    }

    fn everything(&mut self, color: &str) {
        let (w, h) = (finite(self.vp.width_px), finite(self.vp.height_px));
        if let Some(rect) = Rect::from_xywh(0.0, 0.0, w, h) {
            let path = PathBuilder::from_rect(rect);
            self.fill(&path, rgb(color), 1.0);
        }
    }

    fn item(&mut self, item: &DrawItem) {
        match item {
            DrawItem::Background { color } => self.everything(color),
            DrawItem::Polyline { points, style, .. } => {
                if let Some(p) = self.path(points, false) {
                    self.shape(&p, style, false, 1.0);
                }
            }
            DrawItem::Polygon { points, style, .. } => {
                if let Some(p) = self.path(points, true) {
                    self.shape(&p, style, true, 1.0);
                }
            }
            DrawItem::Region { rings, style, .. } => {
                let mut builder = PathBuilder::new();
                for ring in rings {
                    self.add_path(&mut builder, ring, true);
                }
                if let Some(p) = builder.finish() {
                    self.shape(&p, style, true, 1.0);
                }
            }
            DrawItem::Circle { center, radius, style, .. } => {
                let (x, y) = self.at(*center);
                let vp = self.vp;
                let rx = finite(radius.abs() / (vp.xmax - vp.xmin) * vp.width_px);
                let ry = finite(radius.abs() / (vp.ymax - vp.ymin) * vp.height_px);
                let oval = Rect::from_xywh(finite(x) - rx, finite(y) - ry, 2.0 * rx, 2.0 * ry);
                if let Some(p) = oval.and_then(PathBuilder::from_oval) {
                    self.shape(&p, style, true, 1.0);
                }
            }
            DrawItem::Dots { points, style, .. } => {
                for p in points {
                    let (x, y) = self.at(*p);
                    if let Some(p) = self.circle(x, y, f64::from(style.point_size) * 0.3) {
                        self.fill(&p, rgb(&style.color), 0.45);
                    }
                }
            }
            DrawItem::Ghost { items, .. } => self.ghost(items),
            DrawItem::Point { pos, style, label, .. } => {
                self.point(PointStyle::Dot, *pos, style);
                self.point_label(*pos, style, label.as_deref());
            }
            DrawItem::Marker { pos, shape, style, label, .. } => {
                self.point(*shape, *pos, style);
                self.point_label(*pos, style, label.as_deref());
            }
            DrawItem::Text { pos, text, style } => {
                let at = self.at(*pos);
                self.text(at, text, f64::from(style.point_size), &style.color);
            }
            DrawItem::TextBox { pos, plain, style, .. } => {
                let at = self.at(*pos);
                self.text(at, plain, f64::from(style.point_size), &style.color);
            }
            DrawItem::Slider { pos, value, min, max, text, style, .. } => {
                let (x, y) = self.at(*pos);
                let share =
                    if max > min { ((value - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
                let color = rgb(&style.color);
                if let Some(track) = self.path_px(&[(x, y), (x + SLIDER_PX, y)]) {
                    let stroke = Stroke {
                        width: 3.0,
                        line_cap: tiny_skia::LineCap::Round,
                        ..Stroke::default()
                    };
                    self.line(&track, color, &stroke);
                }
                if let Some(knob) = self.circle(x + share * SLIDER_PX, y, KNOB_PX) {
                    self.fill(&knob, color, 1.0);
                }
                self.text((x, y - 12.0), text, POINT_LABEL_PX, &style.color);
            }
        }
    }

    /// En linje mellom punkter gitt i piksler.
    fn path_px(&self, points: &[(f64, f64)]) -> Option<Path> {
        let mut builder = PathBuilder::new();
        for (i, (x, y)) in points.iter().enumerate() {
            if i == 0 {
                builder.move_to(finite(*x), finite(*y));
            } else {
                builder.line_to(finite(*x), finite(*y));
            }
        }
        builder.finish()
    }

    /// Spor tegnes for seg og legges over med lav dekkevne, så overlapp ikke blir mørkere.
    fn ghost(&mut self, items: &[DrawItem]) {
        let Some(layer) = Pixmap::new(self.pixmap.width(), self.pixmap.height()) else { return };
        let below = std::mem::replace(&mut self.pixmap, layer);
        for item in items {
            self.item(item);
        }
        let layer = std::mem::replace(&mut self.pixmap, below);
        let faint = PixmapPaint { opacity: 0.4, ..PixmapPaint::default() };
        self.pixmap.draw_pixmap(0, 0, layer.as_ref(), &faint, Transform::identity(), None);
    }
}

/// Tegner lister til piksler; skriftene leses én gang.
pub(crate) struct Rasterizer(Fonts);

impl Rasterizer {
    pub fn new() -> Rasterizer {
        Rasterizer(Fonts::new())
    }

    /// Tegnelisten på hvit bunn. `scale` er piksler i bildet per piksel i utsnittet. `None` når
    /// størrelsen er ugyldig.
    pub fn render(&self, list: &DrawList, vp: &Viewport, scale: f64) -> Option<Pixmap> {
        let side = |px: f64| {
            let v = (px * scale).round();
            (v.is_finite() && (1.0..=16_384.0).contains(&v)).then_some(v as u32)
        };
        let mut pixmap = Pixmap::new(side(vp.width_px)?, side(vp.height_px)?)?;
        pixmap.fill(Color::WHITE);
        let scale = Transform::from_scale(scale as f32, scale as f32);
        let mut canvas = Canvas { vp, pixmap, scale, fonts: &self.0 };
        for item in &list.items {
            canvas.item(item);
        }
        Some(canvas.pixmap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_fonts_cover_norwegian_greek_and_math() {
        let fonts = Fonts::new();
        assert_eq!(fonts.0.len(), 3);
        let missing: String = "AaÆØÅæøåéαβγδθλμπρσφωΔΣΩ²³°·×÷±√≤≥≠≈∞→⇒∫∑−′₁₂"
            .chars()
            .filter(|c| fonts.glyph(*c).is_none())
            .collect();
        assert!(missing.is_empty(), "mangler: {missing}");
    }

    #[test]
    fn colours_are_read_like_the_svg() {
        assert_eq!(rgb("--obj-1"), (0x0f, 0x7c, 0x85));
        assert_eq!(rgb("#abc"), (0xaa, 0xbb, 0xcc));
        assert_eq!(rgb("tull"), rgb(svg::INK));
        assert_eq!(rgb(svg::INK), (0x1b, 0x24, 0x30));
    }

    #[test]
    fn items_are_painted() {
        let vp = Viewport {
            xmin: -1.0,
            xmax: 1.0,
            ymin: -1.0,
            ymax: 1.0,
            width_px: 40.0,
            height_px: 40.0,
        };
        let style = Style {
            color: "#ff0000".to_owned(),
            width: 4.0,
            dash: Some(vec![3.0]),
            fill_opacity: 1.0,
            point_size: 10.0,
        };
        let list = DrawList {
            items: vec![
                DrawItem::Polygon {
                    points: vec![[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]],
                    style: style.clone(),
                    object: None,
                },
                DrawItem::Text { pos: [-1.0, 0.7], text: "Æ π".to_owned(), style },
            ],
        };
        let image = Rasterizer::new().render(&list, &vp, 2.0).expect("bilde");
        assert_eq!((image.width(), image.height()), (80, 80));
        let middle = image.pixel(40, 40).expect("piksel");
        assert_eq!((middle.red(), middle.green()), (255, 0));
        assert!(Rasterizer::new().render(&list, &vp, 0.0).is_none());
    }
}
