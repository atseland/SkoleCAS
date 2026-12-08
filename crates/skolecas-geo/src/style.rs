//! Utseende og glidere.

use serde::{Deserialize, Serialize};

use crate::{Look, ObjectKind, Point2};

/// Fargene objekter får etter tur. Navnene er CSS-variabler, så temaet bestemmer fargen.
pub const PALETTE: [&str; 6] = ["--obj-1", "--obj-2", "--obj-3", "--obj-4", "--obj-5", "--obj-6"];
/// Fargen på rette linjer, sirkler og andre konstruerte streker.
pub const INK: &str = "--geo-ink";
/// Fargen på avhengige punkter.
pub const DEPENDENT: &str = "--geo-dependent";

/// Hvordan et objekt vises. Mål er i skjermpiksler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Style {
    /// CSS-farge, eller navnet på en CSS-variabel (`--obj-1`).
    pub color: String,
    pub line_thickness: f32,
    pub point_size: f32,
    /// Dekkevne for fyll i mangekanter og vinkler, 0–1.
    pub fill_opacity: f32,
    pub visible: bool,
    pub label_visible: bool,
    /// Høyere lag tegnes øverst.
    pub layer: u8,
    /// Verdien vises eksakt i stedet for som desimaltall.
    pub exact: bool,
    /// Valgene fra egenskapsdialogen.
    pub look: Look,
}

impl Style {
    /// Standardutseendet for en objekttype. `free` skiller dragbare punkter fra avhengige.
    pub fn for_kind(kind: ObjectKind, free: bool) -> Style {
        let color = match kind {
            ObjectKind::Point if free => INK,
            ObjectKind::Point => DEPENDENT,
            ObjectKind::Polygon => PALETTE[0],
            ObjectKind::Sector => PALETTE[0],
            ObjectKind::Angle => PALETTE[0],
            ObjectKind::Vector => PALETTE[2],
            ObjectKind::Function
            | ObjectKind::Equation
            | ObjectKind::Inequality
            | ObjectKind::Curve => PALETTE[0],
            ObjectKind::Point3 if free => INK,
            ObjectKind::Point3 => DEPENDENT,
            ObjectKind::Surface | ObjectKind::Curve3 => PALETTE[0],
            ObjectKind::Plane | ObjectKind::Polygon3 => PALETTE[0],
            ObjectKind::Sphere => PALETTE[1],
            ObjectKind::Vector3 => PALETTE[2],
            ObjectKind::Solid => INK,
            _ => INK,
        };
        Style {
            color: color.to_owned(),
            line_thickness: if matches!(
                kind,
                ObjectKind::Function | ObjectKind::Equation | ObjectKind::Curve
            ) {
                3.0
            } else {
                2.0
            },
            point_size: 5.0,
            fill_opacity: match kind {
                ObjectKind::Polygon
                | ObjectKind::Angle
                | ObjectKind::Inequality
                | ObjectKind::Sector => 0.15,
                _ => 0.0,
            },
            visible: true,
            label_visible: matches!(
                kind,
                ObjectKind::Point
                    | ObjectKind::Angle
                    | ObjectKind::Point3
                    | ObjectKind::Sphere
                    | ObjectKind::Solid
                    | ObjectKind::Plane
                    | ObjectKind::Surface
                    | ObjectKind::Function
                    | ObjectKind::Curve
            ),
            layer: 0,
            exact: true,
            look: Look::default(),
        }
    }
}

/// En glider: grenser og steg for et fritt tall.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SliderSpec {
    pub min: f64,
    pub max: f64,
    /// 0 betyr trinnløs.
    pub step: f64,
    /// Plassering i grafikkfeltet, hvis glideren vises der.
    pub position: Option<Point2>,
}

impl Default for SliderSpec {
    fn default() -> Self {
        SliderSpec { min: -5.0, max: 5.0, step: 0.1, position: None }
    }
}

impl SliderSpec {
    pub(crate) fn is_valid(&self) -> bool {
        self.min.is_finite()
            && self.max.is_finite()
            && self.step.is_finite()
            && self.min <= self.max
            && self.step >= 0.0
    }

    /// Utvid intervallet så `value` ligger innenfor.
    pub(crate) fn include(&mut self, value: f64) {
        if value.is_finite() {
            self.min = self.min.min(value);
            self.max = self.max.max(value);
        }
    }

    /// Nærmeste lovlige verdi.
    pub fn snap(&self, value: f64) -> f64 {
        let mut v = value;
        if self.step > 0.0 {
            v = self.min + ((v - self.min) / self.step).round() * self.step;
            // Fjern avrundingsstøy som `0.30000000000000004`.
            v = (v * 1e10).round() / 1e10;
        }
        v.clamp(self.min, self.max)
    }
}
