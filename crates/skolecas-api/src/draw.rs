//! Tegnelisten for objektene: geometriske former og samplede kurver som primitiver i
//! verdenskoordinater.

use std::f64::consts::{FRAC_PI_2, TAU};

use skolecas_geo::{
    Conic, ConicShape, Construction, Dash, GeoObject, GeoPrimitive, GeoValue, ObjectId, ObjectKind,
    Point2, PointStyle, Shape,
};

use crate::perf::ViewCache;
use crate::{DrawItem, Style, Viewport, format, labels, region, svg};

/// Skriftstørrelsen på etiketter, i piksler.
const LABEL_PX: f32 = 19.0;
/// Radien til vinkelmarkører, i piksler.
const ANGLE_PX: f64 = 26.0;
/// Lengden på pilspissen til vektorer, i piksler.
const ARROW_PX: f64 = 12.0;
/// Strekmønsteret til forhåndsvisning og randen til ulikheter.
pub(crate) const DASH: [f32; 2] = [6.0, 4.0];

/// Diameteren til ringene i endene av en bit, i piksler.
const END_RING_PX: f32 = 8.0;

/// Tegnerekkefølgen: flater nederst, punkter øverst.
const FILL: u8 = 0;
const CURVE: u8 = 1;
const STRAIGHT: u8 = 2;
const LABEL: u8 = 3;
const POINT: u8 = 4;
const WIDGET: u8 = 5;
/// Skriftstørrelsen til tekstobjekter, i piksler.
const TEXT_PX: f32 = 16.0;

fn dash_pattern(dash: Dash) -> Option<Vec<f32>> {
    match dash {
        Dash::Auto | Dash::Solid => None,
        Dash::Dashed => Some(vec![10.0, 7.0]),
        Dash::Dotted => Some(vec![2.0, 4.0]),
        Dash::DashDot => Some(vec![10.0, 4.0, 2.0, 4.0]),
    }
}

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
            dash: if self.preview { Some(DASH.to_vec()) } else { dash_pattern(style.look.dash) },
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

    /// Et punkt på kurven godt inne i utsnittet.
    fn visible_point(&self, conic: &Conic) -> Option<Point2> {
        let vp = *self.vp;
        let inside = |p: &(f64, f64)| {
            p.0 > vp.xmin
                && p.0 < vp.xmin + 0.85 * (vp.xmax - vp.xmin)
                && p.1 > vp.ymin
                && p.1 < vp.ymin + 0.9 * (vp.ymax - vp.ymin)
        };
        let lines = conic.polylines(&numeric(&vp));
        let found = lines
            .iter()
            .flatten()
            .filter(|p| inside(p))
            .max_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)));
        found.map(|&(x, y)| Point2::new(x, y))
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
        self.push(LABEL, layer, DrawItem::Text { pos, text: text.to_owned(), style, axis: None });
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
                let (pos, label) = (xy(*position), label.map(|l| l.text));
                let item = match primitive.style.look.point_style {
                    PointStyle::Dot => DrawItem::Point { pos, style, label, object: id, draggable },
                    shape => DrawItem::Marker { pos, shape, style, label, object: id, draggable },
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
            Shape::Arc { arc } => {
                let radius = arc.radius / self.ux.min(self.uy);
                // Omtrent en strek per fire piksler langs buen.
                let steps = (arc.sweep * radius / 4.0).clamp(8.0, 720.0) as u32;
                let along = (0..=steps).map(|i| xy(arc.at(f64::from(i) / f64::from(steps))));
                if arc.sector {
                    let points: Vec<_> = std::iter::once(xy(arc.center)).chain(along).collect();
                    self.push(FILL, layer, DrawItem::Polygon { points, style, object: id });
                } else {
                    self.polyline(CURVE, layer, along.collect(), style, id);
                }
            }
            Shape::Path { lines } => {
                for line in lines {
                    let points = line.iter().map(|p| xy(*p)).collect();
                    self.polyline(CURVE, layer, points, style.clone(), id);
                }
            }
            Shape::Conic { conic } => {
                if let ConicShape::Point(p) = conic.shape {
                    let item =
                        DrawItem::Point { pos: xy(p), style, label: None, object: id, draggable };
                    self.push(POINT, layer, item);
                } else {
                    for line in conic.polylines(&numeric(self.vp)) {
                        let points = line.into_iter().map(|(x, y)| [x, y]).collect();
                        self.polyline(CURVE, layer, points, style.clone(), id);
                    }
                }
            }
        }
        if let (Some(l), Some(at)) = (label, anchor) {
            // Etiketten står der kurven synes.
            let at = match &primitive.shape {
                Shape::Conic { conic } => self.visible_point(conic).unwrap_or(at),
                _ => at,
            };
            self.label(layer, at, (4.0, 4.0), &l.text, &color);
        }
    }

    fn finish(mut self) -> Vec<DrawItem> {
        // Stabil sortering: innen samme lag og dybde beholdes opprettelsesrekkefølgen.
        self.items.sort_by_key(|(layer, depth, _)| (*layer, *depth));
        self.items.into_iter().map(|(.., item)| item).collect()
    }
}

/// Alle synlige objekter i utsnittet. `wanted` utelater steg som ikke spilles av ennå.
pub(crate) fn objects(
    c: &Construction,
    vp: &Viewport,
    cache: &mut ViewCache<'_>,
    wanted: impl Fn(ObjectId) -> bool,
) -> Vec<DrawItem> {
    let mut painter = Painter::new(vp, false);
    for mut primitive in c.primitives_where(&wanted) {
        let object = primitive.id.and_then(|id| c.get(id));
        let draggable =
            object.is_some_and(|o| o.is_draggable_point() && !o.style.look.unselectable);
        if let (Some(label), Some(object)) = (&mut primitive.label, object) {
            label.text = labels::text(c, object);
        }
        painter.shape(&primitive, draggable);
    }
    for object in c.objects().filter(|o| c.is_shown(o.id) && wanted(o.id)) {
        if object.kind.is_sampled() {
            painter.sampled(c, object, cache);
        } else if object.kind == ObjectKind::Text {
            painter.text_box(c, object);
        }
        painter.slider(c, object);
    }
    painter.finish()
}

impl Painter<'_> {
    /// Grafer, kurver og områder.
    fn sampled(&mut self, c: &Construction, object: &GeoObject, cache: &mut ViewCache<'_>) {
        let vp = *self.vp;
        let layer = object.style.layer;
        let mut style = self.style(&object.style);
        dynamic(c, object, &mut style);
        let ObjectId(id) = object.id;
        // Definisjonen selv er ulikheten; skrivemåten med navn foran brukes ikke her.
        if object.kind == ObjectKind::Inequality
            && let Some(expr) = object.definition.expr()
        {
            if object.style.fill_opacity > 0.0 && object.value.is_defined() {
                let rings = cache.rings(c, object.id, expr, &vp).clone();
                if !rings.is_empty() {
                    let fill = Style { width: 0.0, dash: None, ..style.clone() };
                    let item = DrawItem::Region { rings, style: fill, object: Some(id) };
                    self.push(FILL, layer, item);
                }
            }
            if object.style.look.dash == Dash::Auto && region::is_strict(expr) {
                style.dash = Some(DASH.to_vec());
            }
        }
        let mut anchor = None;
        for line in cache.curves(c, object.id, &vp) {
            let inside = |p: &&(f64, f64)| {
                p.0 > vp.xmin
                    && p.0 < vp.xmin + 0.85 * (vp.xmax - vp.xmin)
                    && p.1 > vp.ymin
                    && p.1 < vp.ymin + 0.9 * (vp.ymax - vp.ymin)
            };
            anchor = line.iter().rfind(inside).copied().or(anchor);
            let points = line.iter().map(|&(x, y)| [x, y]).collect();
            self.polyline(CURVE, layer, points, style.clone(), Some(id));
        }
        // Endene av definisjonsmengden eller bitene: fylt ring der funksjonen har verdien, åpen
        // der grafen bare nærmer seg.
        if object.kind == ObjectKind::Function {
            let ring = Style { point_size: END_RING_PX, dash: None, ..style.clone() };
            for end in c.graph_ends(object.id, &numeric(&vp)) {
                let pos = [end.x, end.y];
                let (style, object) = (ring.clone(), None);
                let item = if end.closed {
                    DrawItem::Point { pos, style, label: None, object, draggable: false }
                } else {
                    let shape = PointStyle::Ring;
                    DrawItem::Marker { pos, shape, style, label: None, object, draggable: false }
                };
                self.push(POINT, layer, item);
            }
        }
        if let Some((x, y)) = anchor.filter(|_| object.style.label_visible) {
            let text = labels::text(c, object);
            self.label(layer, Point2::new(x, y), (6.0, 6.0), &text, &style.color);
        }
    }

    fn text_box(&mut self, c: &Construction, object: &GeoObject) {
        let Some(mut placed) = c.text_placement(object.id) else { return };
        // Verdiene i teksten.
        placed.text = crate::templates::render(c, &placed.text);
        let mut style = Style { point_size: TEXT_PX, ..self.style(&object.style) };
        dynamic(c, object, &mut style);
        let plain = if placed.latex { svg::latex_plain(&placed.text) } else { placed.text.clone() };
        let item = DrawItem::TextBox {
            pos: xy(placed.position),
            text: placed.text,
            latex: placed.latex,
            plain,
            style,
            object: object.id.0,
            draggable: c.is_movable(object.id) && !object.style.look.unselectable,
        };
        self.push(LABEL, object.style.layer, item);
    }

    /// Glideren i grafikkfeltet, for tall som er lagt der.
    fn slider(&mut self, c: &Construction, object: &GeoObject) {
        let Some(spec) = object.slider else { return };
        let (Some(position), Some(value)) = (spec.position, object.value.as_number()) else {
            return;
        };
        let text = match &object.value {
            GeoValue::Angle(a) if !format::radians() => {
                format!("{} = {}°", object.name, format::decimal_text(a.radians.to_degrees()))
            }
            GeoValue::Angle(a) => {
                format!("{} = {} rad", object.name, format::decimal_text(a.radians))
            }
            _ => labels::with_value(c, object),
        };
        let mut style = self.style(&object.style);
        dynamic(c, object, &mut style);
        let item = DrawItem::Slider {
            pos: xy(position),
            value,
            min: spec.min,
            max: spec.max,
            step: spec.step,
            text,
            style,
            object: object.id.0,
            fixed: object.style.look.fixed,
        };
        self.push(WIDGET, object.style.layer, item);
    }
}

fn dynamic(c: &Construction, object: &GeoObject, style: &mut Style) {
    if object.style.look.color_rule.is_some()
        && let Some(color) = c.color_of(object.id)
    {
        style.color = color;
    }
}

/// Én form i et spor.
pub(crate) fn ghost(primitive: &GeoPrimitive, vp: &Viewport) -> Vec<DrawItem> {
    let mut painter = Painter::new(vp, false);
    painter.shape(primitive, false);
    painter.finish()
}

/// En tynn strek uten fyll i fargen `color`, til spor.
pub(crate) fn thin(style: &skolecas_geo::Style, color: &str) -> Style {
    Style {
        color: color.to_owned(),
        width: 1.0,
        dash: dash_pattern(style.look.dash),
        fill_opacity: 0.0,
        point_size: style.point_size * 2.0,
    }
}

/// En ring rundt punktet `pos` i fargen til objektet: punktet som er valgt i en tabell.
pub(crate) fn selected_ring(pos: [f64; 2], style: &skolecas_geo::Style) -> DrawItem {
    let style = Style {
        color: style.color.clone(),
        width: 2.0,
        dash: None,
        fill_opacity: 0.0,
        point_size: style.point_size * 2.0 + 10.0,
    };
    let shape = PointStyle::Ring;
    DrawItem::Marker { pos, shape, style, label: None, object: None, draggable: false }
}

/// Største avstand (piksler) fra et punkt som tas ut av en polylinje, til linjen som blir igjen.
/// Samplingen deler til kurven er flat innenfor 0,25 px, men også til hvert stykke er under 8 px
/// (`skolecas-num`, `sample.rs`), så en bratt eller rett graf får hundrevis av punkter på rette
/// stykker.
const SLIM_PX: f64 = 0.05;
/// Forenklingen gjøres i vinduer med så mange punkter, så tiden vokser lineært med punktene også
/// for kurver som svinger fram og tilbake.
const SLIM_WINDOW: usize = 256;
/// Hvor mye kortere (piksler) en polylinje høyst blir av forenklingen, så et strekmønster langs
/// den ikke forskyves synlig.
const SLIM_SHORTER_PX: f64 = 0.25;

/// Tegnelisten slik den sendes til grensesnittet: punkter i polylinjene som ligger innenfor
/// [`SLIM_PX`] fra linjen mellom naboene, tas ut, så det som tegnes, ser likt ut. Punktene som
/// står igjen, er uendret. En polylinje med flere enn to punkter beholder minst tre, fordi
/// grensesnittet legger vannrette og loddrette linjer med to punkter på pikselgitteret
/// (`crisp` i `ui/src/render.ts`), og ingen blir mer enn [`SLIM_SHORTER_PX`] kortere, så et
/// strekmønster ikke forskyves. Bare svaret på `draw_list` forenkles; eksporten, sporet og
/// skjermleseren bruker de fulle kurvene.
pub(crate) fn slim(list: &mut crate::DrawList, vp: &Viewport) {
    let (kx, ky) = (vp.width_px / (vp.xmax - vp.xmin), vp.height_px / (vp.ymax - vp.ymin));
    if !(kx.is_finite() && ky.is_finite() && kx > 0.0 && ky > 0.0) {
        return;
    }
    for item in &mut list.items {
        // Lukkede kurver (sirkler, ellipser) forenkles ikke: en liten en kunne falle sammen til ett
        // linjestykke fram og tilbake, med en annen strek (Codex F2). Det er funksjonsgrafene som
        // har mange punkter.
        if let DrawItem::Polyline { points, .. } = item
            && points.len() > 2
            && points.first() != points.last()
        {
            *points = slimmed(points, kx, ky);
        }
    }
}

fn slimmed(points: &[[f64; 2]], kx: f64, ky: f64) -> Vec<[f64; 2]> {
    let px: Vec<(f64, f64)> = points.iter().map(|p| (p[0] * kx, p[1] * ky)).collect();
    let last = points.len() - 1;
    let mut keep = vec![false; points.len()];
    let mut stack = Vec::new();
    let length = |indices: &mut dyn Iterator<Item = usize>| {
        let mut previous = indices.next();
        let mut sum = 0.0;
        for i in indices {
            sum += previous.map_or(0.0, |p| (px[i].0 - px[p].0).hypot(px[i].1 - px[p].1));
            previous = Some(i);
        }
        sum
    };
    let mut shortened = 0.0;
    for start in (0..last).step_by(SLIM_WINDOW - 1) {
        let end = (start + SLIM_WINDOW - 1).min(last);
        stack.push((start, end));
        split(&px, &mut stack, &mut keep);
        // Strekmønsteret følger lengden langs linjen: blir den kortere (en kurve som svinger
        // tettere enn toleransen), beholdes vinduet som det er.
        let lost = length(&mut (start..=end)) - length(&mut (start..=end).filter(|&i| keep[i]));
        if shortened + lost > SLIM_SHORTER_PX {
            keep[start..=end].fill(true);
        } else {
            shortened += lost;
        }
    }
    // Midtpunktet beholdes, og de to halvdelene sjekkes på nytt, så også de nye linjestykkene er
    // innenfor toleransen (Codex F3).
    let middle = last / 2;
    if keep.iter().filter(|k| **k).count() == 2 {
        stack.push((0, middle));
        stack.push((middle, last));
        split(&px, &mut stack, &mut keep);
    }
    points.iter().zip(keep).filter_map(|(p, k)| k.then_some(*p)).collect()
}

/// Douglas–Peucker på stykkene i `stack`: endene beholdes, og et stykke deles ved punktet lengst
/// fra linjen mellom endene så lenge det ligger mer enn [`SLIM_PX`] unna.
fn split(px: &[(f64, f64)], stack: &mut Vec<(usize, usize)>, keep: &mut [bool]) {
    while let Some((a, b)) = stack.pop() {
        keep[a] = true;
        keep[b] = true;
        let farthest = (a + 1..b)
            .map(|i| (segment_distance(px[i], px[a], px[b]), i))
            .max_by(|x, y| x.0.total_cmp(&y.0));
        if let Some((distance, i)) = farthest
            && (distance > SLIM_PX || distance.is_nan())
        {
            stack.push((a, i));
            stack.push((i, b));
        }
    }
}

/// Avstanden fra `p` til linjestykket `a`–`b`.
fn segment_distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let d = (b.0 - a.0, b.1 - a.1);
    let len2 = d.0 * d.0 + d.1 * d.1;
    let t = if len2 > 0.0 {
        (((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.0 - a.0 - t * d.0).hypot(p.1 - a.1 - t * d.1)
}

/// Gummistrikken til et verktøy.
pub(crate) fn preview(primitives: &[GeoPrimitive], vp: &Viewport) -> Vec<DrawItem> {
    let mut painter = Painter::new(vp, true);
    for primitive in primitives {
        painter.shape(primitive, false);
    }
    painter.finish()
}

#[cfg(test)]
mod slim_tests {
    use serde_json::json;

    use super::*;
    use crate::{GraphicsFrame, Host, InputResult};

    const VIEW: Viewport = Viewport {
        xmin: -12.0,
        xmax: 12.0,
        ymin: -8.0,
        ymax: 8.0,
        width_px: 1200.0,
        height_px: 800.0,
    };

    fn polylines(items: &[DrawItem]) -> Vec<(Option<u64>, Vec<[f64; 2]>)> {
        items
            .iter()
            .filter_map(|i| match i {
                DrawItem::Polyline { points, object, .. } => Some((*object, points.clone())),
                _ => None,
            })
            .collect()
    }

    /// Hvert punkt som er tatt ut, ligger innenfor `SLIM_PX` fra linjestykket mellom punktene som
    /// står igjen på hver side, og de som står igjen, er de samme punktene i samme rekkefølge.
    fn assert_same_drawing(full: &[[f64; 2]], slim: &[[f64; 2]]) {
        let (kx, ky) = (VIEW.width_px / 24.0, VIEW.height_px / 16.0);
        let px = |p: [f64; 2]| (p[0] * kx, p[1] * ky);
        assert_eq!(slim.first(), full.first());
        assert_eq!(slim.last(), full.last());
        if full.len() > 2 {
            assert!(slim.len() >= 3, "{} punkter", slim.len());
        }
        let mut next = 0;
        for (i, p) in full.iter().enumerate() {
            if slim.get(next) == Some(p) {
                next += 1;
                continue;
            }
            let (a, b) = (slim[next - 1], slim[next]);
            let d = segment_distance(px(*p), px(a), px(b));
            assert!(d <= SLIM_PX, "punkt {i} ligger {d} px fra linjen");
        }
        assert_eq!(next, slim.len(), "punkter som ikke finnes i den fulle linjen");
    }

    #[test]
    fn draw_list_sends_fewer_points_that_draw_the_same() {
        let mut host = Host::new(None);
        let mut ids = Vec::new();
        for text in [
            "f(x) = 300x^2 + 2x - 300",
            "h(x) = 3",
            "g(x) = sin(x)",
            "k(x) = sin(1/x)",
            "m(x) = sin(50x)",
            "x^2 + y^2 = 9",
        ] {
            match host.session.eval_input(text) {
                InputResult::Ok { object } => ids.push(Some(object.id)),
                result => panic!("{text}: {result:?}"),
            }
        }
        let full = polylines(&host.session.draw_list("graphics", &VIEW).items);
        let reply = crate::rpc::call(
            &mut host,
            "draw_list",
            json!({ "view": "graphics", "viewport": VIEW }),
        )
        .expect("draw_list");
        let frame: GraphicsFrame = serde_json::from_value(reply).expect("svar");
        let slim = polylines(&frame.list.items);
        assert_eq!(full.len(), slim.len());
        for ((object, full), (same, slim)) in full.iter().zip(&slim) {
            assert_eq!(object, same);
            assert_same_drawing(full, slim);
        }
        // Den bratte parabelen og den konstante funksjonen er nesten bare rette stykker.
        let count = |lines: &[(Option<u64>, Vec<[f64; 2]>)]| {
            lines.iter().filter(|l| ids[..2].contains(&l.0)).map(|l| l.1.len()).sum::<usize>()
        };
        assert!(count(&slim) * 20 < count(&full), "{} av {}", count(&slim), count(&full));
    }

    /// Antall fargekanaler som er ulike i de to bildene, og den største forskjellen.
    fn difference(a: &crate::DrawList, b: &crate::DrawList, b_view: &Viewport) -> (usize, u8) {
        let rasterizer = crate::raster::Rasterizer::new();
        let a = rasterizer.render(a, &VIEW, 1.0).expect("bilde");
        let b = rasterizer.render(b, b_view, 1.0).expect("bilde");
        let diffs = a.data().iter().zip(b.data()).map(|(x, y)| x.abs_diff(*y)).filter(|d| *d > 0);
        diffs.fold((0, 0), |(n, worst), d| (n + 1, worst.max(d)))
    }

    /// Bildet av de forenklede kurvene skiller seg mye mindre fra det fulle enn det samme bildet
    /// flyttet 0,05 px til siden gjør, og ingen piksel mer enn omtrent ett trinn i
    /// kantutjevningen. Motoren gir selv kurve nr. 2, 3 og 4 hvert sitt strekmønster; i tillegg
    /// prøves alle med samme mønster. `sin(1/x)` svinger tettere enn toleransen nær 0, så der
    /// holder lengdegrensen (`SLIM_SHORTER_PX`) strekmønsteret på plass.
    #[test]
    fn slimmed_curves_paint_the_same_picture() {
        let shift = 0.05 * (VIEW.xmax - VIEW.xmin) / VIEW.width_px;
        let moved = Viewport { xmin: VIEW.xmin + shift, xmax: VIEW.xmax + shift, ..VIEW };
        let mut host = Host::new(None);
        for text in
            ["f(x) = 300x^2 + 2x - 300", "g(x) = sin(x)", "k(x) = sin(1/x)", "m(x) = x^3/20"]
        {
            assert!(matches!(host.session.eval_input(text), InputResult::Ok { .. }), "{text}");
        }
        let engine = host.session.draw_list("graphics", &VIEW);
        let mut same = engine.clone();
        for item in &mut same.items {
            if let DrawItem::Polyline { style, .. } = item {
                style.dash = Some(vec![10.0, 7.0]);
            }
        }
        for full in [engine, same] {
            let mut slimmed = full.clone();
            slim(&mut slimmed, &VIEW);
            let (changed, worst) = difference(&full, &slimmed, &VIEW);
            let (shifted, shifted_worst) = difference(&full, &full, &moved);
            assert!(changed * 5 < shifted, "{changed} mot {shifted} kanaler");
            assert!(worst <= shifted_worst + 30, "største forskjell {worst} mot {shifted_worst}");
        }
    }

    #[test]
    fn a_straight_line_keeps_three_points() {
        let line: Vec<[f64; 2]> = (0..=100).map(|i| [f64::from(i) * 0.1 - 5.0, 3.0]).collect();
        let slim = slimmed(&line, 50.0, 50.0);
        assert_eq!(slim, vec![line[0], line[50], line[100]]);
    }
}
