//! Tegnelisten for objektene: geometriske former og samplede kurver som primitiver i
//! verdenskoordinater.

use std::f64::consts::{FRAC_PI_2, TAU};

use skolecas_geo::{Construction, GeoPrimitive, ObjectId, ObjectKind, Point2, Shape};

use crate::{DrawItem, Style, Viewport};

/// Skriftstørrelsen på etiketter, i piksler.
const LABEL_PX: f32 = 13.0;
/// Radien til vinkelmarkører, i piksler.
const ANGLE_PX: f64 = 26.0;
/// Lengden på pilspissen til vektorer, i piksler.
const ARROW_PX: f64 = 12.0;
/// Strekmønsteret til forhåndsvisning og randen til ulikheter.
const DASH: [f32; 2] = [6.0, 4.0];

/// Tegnerekkefølgen: flater nederst, punkter øverst.
const FILL: u8 = 0;
const CURVE: u8 = 1;
const STRAIGHT: u8 = 2;
const LABEL: u8 = 3;
const POINT: u8 = 4;

pub(crate) fn numeric(vp: &Viewport) -> skolecas_geo::Viewport {
    skolecas_geo::Viewport {
        xmin: vp.xmin,
        xmax: vp.xmax,
        ymin: vp.ymin,
        ymax: vp.ymax,
        px_width: vp.width_px,
        px_height: vp.height_px,
    }
}

struct Painter<'a> {
    vp: &'a Viewport,
    /// Verdensenheter per piksel, vannrett og loddrett.
    ux: f64,
    uy: f64,
    preview: bool,
    items: Vec<(u8, u8, DrawItem)>,
}

fn xy(p: Point2) -> [f64; 2] {
    [p.x, p.y]
}

impl<'a> Painter<'a> {
    fn new(vp: &'a Viewport, preview: bool) -> Self {
        Painter {
            vp,
            ux: (vp.xmax - vp.xmin) / vp.width_px,
            uy: (vp.ymax - vp.ymin) / vp.height_px,
            preview,
            items: Vec::new(),
        }
    }

    fn style(&self, style: &skolecas_geo::Style) -> Style {
        Style {
            color: style.color.clone(),
            width: style.line_thickness,
            dash: self.preview.then(|| DASH.to_vec()),
            fill_opacity: if self.preview { style.fill_opacity / 2.0 } else { style.fill_opacity },
            point_size: style.point_size * 2.0,
        }
    }

    fn push(&mut self, depth: u8, layer: u8, item: DrawItem) {
        self.items.push((layer, depth, item));
    }

    fn polyline(
        &mut self,
        depth: u8,
        layer: u8,
        points: Vec<[f64; 2]>,
        style: Style,
        id: Option<u64>,
    ) {
        self.push(depth, layer, DrawItem::Polyline { points, style, object: id });
    }

    /// Delen av `origin + t·dir`, `t` i `[min, max]`, som ligger i utsnittet med litt margin.
    fn clip(&self, origin: Point2, dir: Point2, min: f64, max: f64) -> Option<(Point2, Point2)> {
        let (mx, my) = ((self.vp.xmax - self.vp.xmin) * 0.05, (self.vp.ymax - self.vp.ymin) * 0.05);
        let (mut lo, mut hi) = (min, max);
        for (p, d, low, high) in [
            (origin.x, dir.x, self.vp.xmin - mx, self.vp.xmax + mx),
            (origin.y, dir.y, self.vp.ymin - my, self.vp.ymax + my),
        ] {
            if d == 0.0 {
                if p < low || p > high {
                    return None;
                }
            } else {
                let (a, b) = ((low - p) / d, (high - p) / d);
                lo = lo.max(a.min(b));
                hi = hi.min(a.max(b));
            }
        }
        (lo < hi).then(|| (origin + dir * lo, origin + dir * hi))
    }

    /// Etikett med venstre ende av grunnlinjen `(dx, dy)` piksler fra `at`.
    fn label(&mut self, layer: u8, at: Point2, (dx, dy): (f64, f64), text: &str, color: &str) {
        let pos = [at.x + dx * self.ux, at.y + dy * self.uy];
        let style = Style {
            color: color.to_owned(),
            width: 1.0,
            dash: None,
            fill_opacity: 0.0,
            point_size: LABEL_PX,
        };
        self.push(LABEL, layer, DrawItem::Text { pos, text: text.to_owned(), style });
    }

    fn shape(&mut self, primitive: &GeoPrimitive, draggable: bool) {
        let style = self.style(&primitive.style);
        let layer = primitive.style.layer;
        let id = primitive.id.map(|i| i.0);
        let label = primitive.label.clone();
        let color = style.color.clone();
        let mut anchor = label.as_ref().map(|l| l.anchor);
        match &primitive.shape {
            Shape::Point { position } => {
                let item = DrawItem::Point {
                    pos: xy(*position),
                    style,
                    label: label.map(|l| l.text),
                    object: id,
                    draggable,
                };
                return self.push(POINT, layer, item);
            }
            Shape::Line { point, direction } | Shape::Ray { origin: point, direction } => {
                let min = if matches!(primitive.shape, Shape::Ray { .. }) {
                    0.0
                } else {
                    f64::NEG_INFINITY
                };
                let Some((a, b)) = self.clip(*point, *direction, min, f64::INFINITY) else {
                    return;
                };
                anchor = anchor.map(|_| a + (b - a) * 0.8);
                self.polyline(STRAIGHT, layer, vec![xy(a), xy(b)], style, id);
            }
            Shape::Segment { from, to } => {
                self.polyline(STRAIGHT, layer, vec![xy(*from), xy(*to)], style, id);
            }
            Shape::Vector { from, to } => {
                self.polyline(STRAIGHT, layer, vec![xy(*from), xy(*to)], style.clone(), id);
                // Pilspissen får samme form uansett zoom.
                let pixels = Point2::new((to.x - from.x) / self.ux, (to.y - from.y) / self.uy);
                if let Some(d) = pixels.unit() {
                    let corner = |side: f64| {
                        let back = d * -ARROW_PX + d.perp() * (side * ARROW_PX * 0.4);
                        [to.x + back.x * self.ux, to.y + back.y * self.uy]
                    };
                    let head = vec![xy(*to), corner(1.0), corner(-1.0)];
                    let style = Style { fill_opacity: 1.0, dash: None, ..style };
                    self.push(
                        STRAIGHT,
                        layer,
                        DrawItem::Polygon { points: head, style, object: id },
                    );
                }
            }
            Shape::Circle { center, radius } => {
                let item =
                    DrawItem::Circle { center: xy(*center), radius: *radius, style, object: id };
                self.push(CURVE, layer, item);
            }
            Shape::Polygon { points } => {
                // Sidene tegnes som egne linjestykker når de finnes.
                let points = points.iter().map(|p| xy(*p)).collect();
                self.push(FILL, layer, DrawItem::Polygon { points, style, object: id });
            }
            Shape::Angle { vertex, start, sweep } => {
                let radius = ANGLE_PX * self.ux;
                let at = |angle: f64, r: f64| *vertex + Point2::polar(angle) * r;
                let mut points = vec![xy(*vertex)];
                if (sweep - FRAC_PI_2).abs() < 1e-9 {
                    let side = radius * 0.7;
                    let (a, b) = (at(*start, side), at(start + sweep, side));
                    points.extend([xy(a), xy(a + (b - *vertex)), xy(b)]);
                } else {
                    let steps = ((sweep / TAU * 72.0).ceil() as u32).max(2);
                    points.extend(
                        (0..=steps).map(|i| {
                            xy(at(start + sweep * f64::from(i) / f64::from(steps), radius))
                        }),
                    );
                }
                self.push(FILL, layer, DrawItem::Polygon { points, style, object: id });
                anchor = anchor.map(|_| at(start + sweep / 2.0, radius * 1.5));
            }
        }
        if let (Some(l), Some(at)) = (label, anchor) {
            self.label(layer, at, (4.0, 4.0), &l.text, &color);
        }
    }

    fn finish(mut self) -> Vec<DrawItem> {
        // Stabil sortering: innen samme lag og dybde beholdes opprettelsesrekkefølgen.
        self.items.sort_by_key(|(layer, depth, _)| (*layer, *depth));
        self.items.into_iter().map(|(.., item)| item).collect()
    }
}

/// Alle synlige objekter i utsnittet.
pub(crate) fn objects(c: &Construction, vp: &Viewport) -> Vec<DrawItem> {
    let mut painter = Painter::new(vp, false);
    for primitive in c.primitives() {
        let draggable =
            primitive.id.and_then(|id| c.get(id)).is_some_and(|o| o.is_draggable_point());
        painter.shape(&primitive, draggable);
    }
    let view = numeric(vp);
    for object in c.objects().filter(|o| o.style.visible && o.kind.is_sampled()) {
        let mut style = painter.style(&object.style);
        if object.kind == ObjectKind::Inequality {
            style.dash = Some(DASH.to_vec());
        }
        let ObjectId(id) = object.id;
        let mut anchor = None;
        for line in c.curves(object.id, &view) {
            let inside = |p: &&(f64, f64)| {
                p.0 > vp.xmin
                    && p.0 < vp.xmin + 0.85 * (vp.xmax - vp.xmin)
                    && p.1 > vp.ymin
                    && p.1 < vp.ymin + 0.9 * (vp.ymax - vp.ymin)
            };
            anchor = line.iter().rfind(inside).copied().or(anchor);
            let points = line.into_iter().map(|(x, y)| [x, y]).collect();
            painter.polyline(CURVE, object.style.layer, points, style.clone(), Some(id));
        }
        if let Some((x, y)) = anchor.filter(|_| object.style.label_visible) {
            painter.label(
                object.style.layer,
                Point2::new(x, y),
                (6.0, 6.0),
                &object.name,
                &style.color,
            );
        }
    }
    painter.finish()
}

/// Gummistrikken til et verktøy.
pub(crate) fn preview(primitives: &[GeoPrimitive], vp: &Viewport) -> Vec<DrawItem> {
    let mut painter = Painter::new(vp, true);
    for primitive in primitives {
        painter.shape(primitive, false);
    }
    painter.finish()
}
