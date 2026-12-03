//! Utseende og glidere.

use serde::{Deserialize, Serialize};

use crate::{ObjectKind, Point2};

/// sRGB-farge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Color { r, g, b }
    }
}

/// Hvordan et objekt vises. Mål er i skjermpiksler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub color: Color,
    pub line_thickness: f32,
    pub point_size: f32,
    /// Dekkevne for fyll i mangekanter og vinkler, 0–1.
    pub fill_opacity: f32,
    pub visible: bool,
    pub label_visible: bool,
    /// Høyere lag tegnes øverst.
    pub layer: u8,
}

impl Style {
    /// Standardutseendet for en objekttype. `free` skiller dragbare punkter fra avhengige.
    pub fn for_kind(kind: ObjectKind, free: bool) -> Style {
        let color = match kind {
            ObjectKind::Point if free => Color::rgb(36, 99, 235),
            ObjectKind::Point => Color::rgb(82, 88, 102),
            ObjectKind::Polygon => Color::rgb(194, 98, 24),
            ObjectKind::Angle => Color::rgb(22, 128, 92),
            ObjectKind::Vector => Color::rgb(126, 62, 168),
            _ => Color::rgb(40, 44, 52),
        };
        Style {
            color,
            line_thickness: 2.0,
            point_size: 5.0,
            fill_opacity: match kind {
                ObjectKind::Polygon | ObjectKind::Angle => 0.15,
                _ => 0.0,
            },
            visible: true,
            label_visible: matches!(kind, ObjectKind::Point | ObjectKind::Angle),
            layer: 0,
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
