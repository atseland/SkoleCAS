//! Tegnelisten som piksler. Rasteriseringen skjer i Rust med medfølgende skrifter, så bildene blir
//! like på alle plattformer. Mål og former deles med [`crate::svg`] i [`crate::shapes`].

use crate::shapes::{self, Marker, Outline, Surface};
use epaint_default_fonts::{HACK_REGULAR, NOTO_EMOJI_REGULAR, UBUNTU_LIGHT};
use tiny_skia::{
    Color, FillRule, LineJoin, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke,
    StrokeDash, Transform,
};
use ttf_parser::{Face, GlyphId, OutlineBuilder};

use crate::{DrawItem, DrawList, Style, Viewport, svg};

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
struct Glyph<'a> {
    path: &'a mut PathBuilder,
    x: f32,
    y: f32,
    scale: f32,
}

impl Glyph<'_> {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.scale, self.y - y * self.scale)
    }
}

impl OutlineBuilder for Glyph<'_> {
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

/// En linje gjennom punkter gitt i piksler.
fn add_path(builder: &mut PathBuilder, points: impl IntoIterator<Item = (f64, f64)>, closed: bool) {
    let mut empty = true;
    for (x, y) in points {
        if empty {
            builder.move_to(finite(x), finite(y));
        } else {
            builder.line_to(finite(x), finite(y));
        }
        empty = false;
    }
    if closed && !empty {
        builder.close();
    }
}

fn path(points: impl IntoIterator<Item = (f64, f64)>, closed: bool) -> Option<Path> {
    let mut builder = PathBuilder::new();
    add_path(&mut builder, points, closed);
    builder.finish()
}

struct Canvas<'a> {
    vp: &'a Viewport,
    pixmap: Pixmap,
    scale: Transform,
    fonts: &'a Fonts,
}

impl Canvas<'_> {
    fn fill(&mut self, path: &Path, color: (u8, u8, u8), opacity: f64) {
        self.pixmap.fill_path(path, &paint(color, opacity), FillRule::Winding, self.scale, None);
    }

    fn line(&mut self, path: &Path, color: (u8, u8, u8), stroke: &Stroke) {
        self.pixmap.stroke_path(path, &paint(color, 1.0), stroke, self.scale, None);
    }

    /// Fyll og strek etter objektets stil.
    fn shape(&mut self, path: &Path, style: &Style, filled: bool) {
        let color = rgb(&style.color);
        if filled && style.fill_opacity > 0.0 {
            self.fill(path, color, f64::from(style.fill_opacity));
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
}

impl Surface for Canvas<'_> {
    fn viewport(&self) -> &Viewport {
        self.vp
    }

    fn background(&mut self, color: &str) {
        let (w, h) = (finite(self.vp.width_px), finite(self.vp.height_px));
        if let Some(rect) = Rect::from_xywh(0.0, 0.0, w, h) {
            let path = PathBuilder::from_rect(rect);
            self.fill(&path, rgb(color), 1.0);
        }
    }

    fn outline(&mut self, outline: Outline<'_>, style: &Style, _object: Option<u64>) {
        let vp = self.vp;
        let pixels =
            |points: &[[f64; 2]]| points.iter().map(|p| shapes::pixel(vp, *p)).collect::<Vec<_>>();
        let filled = !matches!(outline, Outline::Line(_));
        let built = match outline {
            Outline::Line(points) => path(pixels(points), false),
            Outline::Area(points) => path(pixels(points), true),
            Outline::Region(rings) => {
                let mut builder = PathBuilder::new();
                for ring in rings {
                    add_path(&mut builder, pixels(ring), true);
                }
                builder.finish()
            }
            Outline::Oval { center: (x, y), radii: (rx, ry) } => {
                let (rx, ry) = (finite(rx), finite(ry));
                Rect::from_xywh(finite(x) - rx, finite(y) - ry, 2.0 * rx, 2.0 * ry)
                    .and_then(PathBuilder::from_oval)
            }
        };
        if let Some(p) = built {
            self.shape(&p, style, filled);
        }
    }

    fn mark(
        &mut self,
        marker: Marker,
        (x, y): (f64, f64),
        r: f64,
        color: &str,
        _object: Option<u64>,
    ) {
        let color = rgb(color);
        let thin = Stroke { width: f32::from(shapes::MARKER_STROKE_PX), ..Stroke::default() };
        match marker {
            Marker::Disc => {
                if let Some(p) = self.circle(x, y, r) {
                    self.fill(&p, color, 1.0);
                }
            }
            Marker::Ring => {
                if let Some(p) = self.circle(x, y, r) {
                    self.fill(&p, rgb(shapes::PAPER), 1.0);
                    self.line(&p, color, &thin);
                }
            }
            Marker::Cross(strokes) => {
                let mut builder = PathBuilder::new();
                for ends in strokes {
                    add_path(&mut builder, ends, false);
                }
                if let Some(p) = builder.finish() {
                    self.line(&p, color, &thin);
                }
            }
            Marker::Corners(corners) => {
                if let Some(p) = path(corners, true) {
                    self.fill(&p, color, 1.0);
                }
            }
        }
    }

    fn dot(&mut self, (x, y): (f64, f64), r: f64, color: &str, _object: u64) {
        if let Some(p) = self.circle(x, y, r) {
            self.fill(&p, rgb(color), shapes::DOT_OPACITY);
        }
    }

    fn track(&mut self, ends: [(f64, f64); 2], color: &str, _object: u64) {
        if let Some(track) = path(ends, false) {
            let stroke = Stroke {
                width: f32::from(shapes::TRACK_PX),
                line_cap: tiny_skia::LineCap::Round,
                ..Stroke::default()
            };
            self.line(&track, rgb(color), &stroke);
        }
    }

    fn text(&mut self, (x, y): (f64, f64), content: &str, size: f64, color: &str) {
        let mut builder = PathBuilder::new();
        let mut pen = finite(x);
        for c in content.chars().map(|c| if matches!(c, '\t' | '\n') { ' ' } else { c }) {
            let Some((face, glyph)) = self.fonts.glyph(c) else { continue };
            let scale = finite(size) / f32::from(face.units_per_em());
            let mut outline = Glyph { path: &mut builder, x: pen, y: finite(y), scale };
            face.outline_glyph(glyph, &mut outline);
            pen += f32::from(face.glyph_hor_advance(glyph).unwrap_or(0)) * scale;
        }
        let Some(path) = builder.finish() else { return };
        let width = f32::from(shapes::HALO_PX);
        let halo = Stroke { width, line_join: LineJoin::Round, ..Stroke::default() };
        self.line(&path, rgb(shapes::PAPER), &halo);
        self.fill(&path, rgb(color), 1.0);
    }

    /// Spor tegnes for seg og legges over med lav dekkevne, så overlapp ikke blir mørkere.
    fn ghost(&mut self, items: &[DrawItem], _object: u64) {
        let Some(layer) = Pixmap::new(self.pixmap.width(), self.pixmap.height()) else { return };
        let below = std::mem::replace(&mut self.pixmap, layer);
        for item in items {
            self.item(item);
        }
        let layer = std::mem::replace(&mut self.pixmap, below);
        let faint = PixmapPaint { opacity: shapes::GHOST_OPACITY, ..PixmapPaint::default() };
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
        assert_eq!(rgb("--obj-1"), (0x0e, 0x76, 0x6d));
        assert_eq!(rgb("#abc"), (0xaa, 0xbb, 0xcc));
        assert_eq!(rgb("tull"), rgb(svg::INK));
        assert_eq!(rgb(svg::INK), (0x0d, 0x20, 0x44));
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
                DrawItem::Text { pos: [-1.0, 0.7], text: "Æ π".to_owned(), style, axis: None },
            ],
        };
        let image = Rasterizer::new().render(&list, &vp, 2.0).expect("bilde");
        assert_eq!((image.width(), image.height()), (80, 80));
        let middle = image.pixel(40, 40).expect("piksel");
        assert_eq!((middle.red(), middle.green()), (255, 0));
        assert!(Rasterizer::new().render(&list, &vp, 0.0).is_none());
    }
}
