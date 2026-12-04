//! Målene og formene begge tegnerne ([`crate::svg`] og [`crate::raster`]) bruker, så et bilde blir
//! likt i begge formatene. Alt er i piksler i utsnittet.

use skolecas_geo::PointStyle;

use crate::Viewport;
use crate::contract::SLIDER_PX;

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
