//! Typene som sendes mellom Rust og brukergrensesnittet.

use serde::{Deserialize, Serialize};

/// Utsnitt av verdensplanet og størrelsen det tegnes i (CSS-piksler).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Viewport {
    pub xmin: f64,
    pub xmax: f64,
    pub ymin: f64,
    pub ymax: f64,
    pub width_px: f64,
    pub height_px: f64,
}

/// Utseendet til et tegneelement. Mål er i skjermpiksler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Style {
    /// CSS-farge.
    pub color: String,
    /// Strektykkelse.
    pub width: f32,
    /// Vekselvis strek og mellomrom; `None` er heltrukken linje.
    pub dash: Option<Vec<f32>>,
    pub fill_opacity: f32,
    /// Diameter for punkter, skriftstørrelse for tekst.
    pub point_size: f32,
}

/// Ett primitivt tegneelement i verdenskoordinater.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DrawItem {
    Polyline {
        points: Vec<[f64; 2]>,
        style: Style,
    },
    Point {
        pos: [f64; 2],
        style: Style,
        label: Option<String>,
    },
    /// `pos` er venstre ende av grunnlinjen.
    Text {
        pos: [f64; 2],
        text: String,
        style: Style,
    },
    /// Lukket flate; fylles med `style.fill_opacity`.
    Polygon {
        points: Vec<[f64; 2]>,
        style: Style,
    },
    /// `radius` er i verdensenheter.
    Circle {
        center: [f64; 2],
        radius: f64,
        style: Style,
    },
}

/// Tegneliste; elementene tegnes i rekkefølge.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DrawList {
    pub items: Vec<DrawItem>,
}

/// Et objekt i algebrafeltet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectDto {
    pub id: u64,
    pub name: Option<String>,
    /// Kanonisk tekstform.
    pub text: String,
    pub latex: String,
}

/// Svaret på en inntasting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum InputResult {
    Ok {
        object: ObjectDto,
    },
    /// `start` og `end` er posisjoner i UTF-16-enheter, slik JavaScript teller.
    Error {
        message: String,
        start: usize,
        end: usize,
    },
}
