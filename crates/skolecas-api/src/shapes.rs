//! Målene og formene begge tegnerne ([`crate::svg`] og [`crate::raster`]) bruker, så et bilde blir
//! likt i begge formatene. Hvilke deler hvert element i tegnelisten består av, står i
//! [`Surface::item`]; tegnerne lager bare delene. Alt er i piksler i utsnittet, om ikke annet står.

use skolecas_geo::PointStyle;

use crate::contract::{KNOB_PX, POINT_LABEL_PX, SLIDER_PX};
use crate::{DrawItem, Style, Viewport};

/// Fargen på papiret, randen rundt tekst og det indre av en ring.
pub(crate) const PAPER: &str = "#ffffff";
/// Bredden på randen rundt tekst.
pub(crate) const HALO_PX: u8 = 3;
/// Streken i en ring og et kryss.
pub(crate) const MARKER_STROKE_PX: u8 = 2;
/// Skinnen under en glider.
pub(crate) const TRACK_PX: u8 = 3;
/// Sporprikkene: radius som andel av punktstørrelsen, og dekkevnen.
pub(crate) const DOT_RADIUS: f64 = 0.3;
pub(crate) const DOT_OPACITY: f64 = 0.45;
/// Dekkevnen til et spor av hele figurer.
pub(crate) const GHOST_OPACITY: f32 = 0.4;

/// Et koordinatpunkt som piksler.
pub(crate) fn pixel(vp: &Viewport, [x, y]: [f64; 2]) -> (f64, f64) {
    (
        (x - vp.xmin) / (vp.xmax - vp.xmin) * vp.width_px,
        (vp.ymax - y) / (vp.ymax - vp.ymin) * vp.height_px,
    )
}

/// Halvaksene i piksler til en sirkel med radius `radius` i koordinater.
pub(crate) fn radii(vp: &Viewport, radius: f64) -> (f64, f64) {
    (
        radius.abs() / (vp.xmax - vp.xmin) * vp.width_px,
        radius.abs() / (vp.ymax - vp.ymin) * vp.height_px,
    )
}

/// Slik et punkt tegnes rundt `(x, y)` med radius `r`.
pub(crate) enum Marker {
    /// Fylt skive.
    Disc,
    /// Skive i papirfargen med farget kant.
    Ring,
    /// To streker.
    Cross([[(f64, f64); 2]; 2]),
    /// Fylt mangekant.
    Corners([(f64, f64); 4]),
}

pub(crate) fn marker(shape: PointStyle, (x, y): (f64, f64), r: f64) -> Marker {
    let around = |offsets: [(f64, f64); 4]| Marker::Corners(offsets.map(|(a, b)| (x + a, y + b)));
    match shape {
        PointStyle::Dot => Marker::Disc,
        PointStyle::Ring => Marker::Ring,
        PointStyle::Cross => {
            Marker::Cross([[(x - r, y - r), (x + r, y + r)], [(x - r, y + r), (x + r, y - r)]])
        }
        PointStyle::Square => around([(-r, -r), (r, -r), (r, r), (-r, r)]),
        PointStyle::Diamond => {
            let s = 1.3 * r;
            around([(0.0, -s), (s, 0.0), (0.0, s), (-s, 0.0)])
        }
    }
}

/// Hvor navnet på et punkt skrives.
pub(crate) fn label_at((x, y): (f64, f64), r: f64) -> (f64, f64) {
    (x + r + 3.0, y - r - 3.0)
}

/// En glider med venstre ende i `(x, y)`.
pub(crate) struct Slider {
    pub track: [(f64, f64); 2],
    pub knob: (f64, f64),
    pub text: (f64, f64),
}

pub(crate) fn slider((x, y): (f64, f64), value: f64, min: f64, max: f64) -> Slider {
    let share = if max > min { ((value - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
    Slider {
        track: [(x, y), (x + SLIDER_PX, y)],
        knob: (x + share * SLIDER_PX, y),
        text: (x, y - 12.0),
    }
}

/// Omrisset til et element som har strek eller fyll. Punktlistene er i koordinater.
pub(crate) enum Outline<'a> {
    /// Åpen linje; fylles ikke.
    Line(&'a [[f64; 2]]),
    /// Lukket mangekant.
    Area(&'a [[f64; 2]]),
    /// Ringer som ikke overlapper.
    Region(&'a [Vec<[f64; 2]>]),
    /// Ellipse med sentrum og halvakser i piksler.
    Oval { center: (f64, f64), radii: (f64, f64) },
}

/// En flate å tegne på. `object` er objektet delen viser; `None` for rutenett og akser.
pub(crate) trait Surface {
    fn viewport(&self) -> &Viewport;

    /// Fyll hele visningen.
    fn background(&mut self, color: &str);

    fn outline(&mut self, outline: Outline<'_>, style: &Style, object: Option<u64>);

    fn mark(&mut self, marker: Marker, at: (f64, f64), r: f64, color: &str, object: Option<u64>);

    /// En prikk i et spor.
    fn dot(&mut self, at: (f64, f64), r: f64, color: &str, object: u64);

    /// Skinnen under en glider.
    fn track(&mut self, ends: [(f64, f64); 2], color: &str, object: u64);

    /// Tekst med rand i papirfargen; `at` er venstre ende av grunnlinjen.
    fn text(&mut self, at: (f64, f64), content: &str, size: f64, color: &str);

    /// Elementer som tegnes samlet og svakt ([`GHOST_OPACITY`]).
    fn ghost(&mut self, items: &[DrawItem], object: u64);

    fn point(
        &mut self,
        shape: PointStyle,
        pos: [f64; 2],
        style: &Style,
        label: Option<&str>,
        object: Option<u64>,
    ) {
        let at = pixel(self.viewport(), pos);
        let r = f64::from(style.point_size) / 2.0;
        self.mark(marker(shape, at, r), at, r, &style.color, object);
        if let Some(label) = label {
            self.text(label_at(at, r), label, POINT_LABEL_PX, &style.color);
        }
    }

    fn item(&mut self, item: &DrawItem) {
        match item {
            DrawItem::Background { color } => self.background(color),
            DrawItem::Polyline { points, style, object } => {
                self.outline(Outline::Line(points), style, *object);
            }
            DrawItem::Polygon { points, style, object } => {
                self.outline(Outline::Area(points), style, *object);
            }
            DrawItem::Region { rings, style, object } => {
                self.outline(Outline::Region(rings), style, *object);
            }
            DrawItem::Circle { center, radius, style, object } => {
                let center = pixel(self.viewport(), *center);
                let radii = radii(self.viewport(), *radius);
                self.outline(Outline::Oval { center, radii }, style, *object);
            }
            DrawItem::Dots { points, style, object } => {
                let r = f64::from(style.point_size) * DOT_RADIUS;
                for p in points {
                    let at = pixel(self.viewport(), *p);
                    self.dot(at, r, &style.color, *object);
                }
            }
            DrawItem::Ghost { items, object } => self.ghost(items, *object),
            DrawItem::Point { pos, style, label, object, .. } => {
                self.point(PointStyle::Dot, *pos, style, label.as_deref(), *object);
            }
            DrawItem::Marker { pos, shape, style, label, object, .. } => {
                self.point(*shape, *pos, style, label.as_deref(), *object);
            }
            DrawItem::Text { pos, text, style, .. }
            | DrawItem::TextBox { pos, plain: text, style, .. } => {
                let at = pixel(self.viewport(), *pos);
                self.text(at, text, f64::from(style.point_size), &style.color);
            }
            DrawItem::Slider { pos, value, min, max, text, style, object, .. } => {
                let parts = slider(pixel(self.viewport(), *pos), *value, *min, *max);
                self.track(parts.track, &style.color, *object);
                self.mark(Marker::Disc, parts.knob, KNOB_PX, &style.color, Some(*object));
                self.text(parts.text, text, POINT_LABEL_PX, &style.color);
            }
        }
    }
}
