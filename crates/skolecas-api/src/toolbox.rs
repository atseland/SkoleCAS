//! Verktøyene grensesnittet kan velge: navnet det sender, verktøyet i motoren og tallet eller
//! teksten verktøyet spør om. Dette er det eneste stedet navnene står.

use serde::{Deserialize, Serialize};
use skolecas_geo::{SpaceTool, Tool};

/// Verktøyene i planet.
const PLANE: [(&str, Tool); 46] = [
    ("move", Tool::Move),
    ("point", Tool::Point),
    ("pointOnObject", Tool::PointOnObject),
    ("intersect", Tool::Intersect),
    ("midpoint", Tool::Midpoint),
    ("line", Tool::Line),
    ("segment", Tool::Segment),
    ("segmentFixed", Tool::SegmentFixedLength),
    ("ray", Tool::Ray),
    ("vector", Tool::Vector),
    ("parallel", Tool::Parallel),
    ("perpendicular", Tool::Perpendicular),
    ("perpBisector", Tool::PerpBisector),
    ("angleBisector", Tool::AngleBisector),
    ("tangents", Tool::Tangents),
    ("polygon", Tool::Polygon),
    ("regularPolygon", Tool::RegularPolygon),
    ("circle", Tool::CircleCenterPoint),
    ("circleRadius", Tool::CircleCenterRadius),
    ("circle3", Tool::Circle3Points),
    ("angle", Tool::Angle),
    ("distance", Tool::Distance),
    ("area", Tool::Area),
    ("slope", Tool::Slope),
    ("reflect", Tool::Reflect),
    ("rotate", Tool::Rotate),
    ("translate", Tool::Translate),
    ("dilate", Tool::Dilate),
    ("slider", Tool::Slider),
    ("ellipse", Tool::Ellipse),
    ("hyperbola", Tool::Hyperbola),
    ("parabola", Tool::Parabola),
    ("conic5", Tool::ConicFivePoints),
    ("locus", Tool::Locus),
    ("median", Tool::Median),
    ("centroid", Tool::Centroid),
    ("circumcenter", Tool::Circumcenter),
    ("incenter", Tool::Incenter),
    ("incircle", Tool::Incircle),
    ("arc", Tool::Arc),
    ("arc3", Tool::ArcThrough),
    ("sector", Tool::Sector),
    ("sector3", Tool::SectorThrough),
    ("semicircle", Tool::Semicircle),
    ("compass", Tool::Compass),
    ("text", Tool::Text),
];

/// Verktøyene i rommet. Noen har samme navn som et verktøy i planet.
const SPACE: [(&str, SpaceTool); 9] = [
    ("point", SpaceTool::Point),
    ("line", SpaceTool::Line),
    ("plane", SpaceTool::Plane),
    ("sphere", SpaceTool::Sphere),
    ("prism", SpaceTool::Prism),
    ("pyramid", SpaceTool::Pyramid),
    ("intersect", SpaceTool::Intersect),
    ("distance", SpaceTool::Distance),
    ("volume", SpaceTool::Volume),
];

/// Hva et verktøy spør om når klikkene er gjort.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ValueKind {
    Length,
    Angle,
    Corners,
    Factor,
    Height,
    Text,
}

/// Spørsmålet fra et verktøy som venter på en verdi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValueQuestion {
    pub kind: ValueKind,
    /// Det feltet foreslår.
    pub initial: String,
}

fn question(kind: ValueKind, initial: &str) -> ValueQuestion {
    ValueQuestion { kind, initial: initial.to_owned() }
}

pub(crate) fn plane_tool(id: &str) -> Option<Tool> {
    PLANE.iter().find(|(name, _)| *name == id).map(|(_, tool)| *tool)
}

pub(crate) fn space_tool(id: &str) -> Option<SpaceTool> {
    SPACE.iter().find(|(name, _)| *name == id).map(|(_, tool)| *tool)
}

/// Alle navnene, hvert én gang.
pub(crate) fn ids() -> Vec<&'static str> {
    let mut ids: Vec<&str> = PLANE.iter().map(|(name, _)| *name).collect();
    ids.extend(SPACE.iter().map(|(name, _)| *name).filter(|name| plane_tool(name).is_none()));
    ids
}

/// Spørsmålet fra et verktøy i planet som venter på en verdi.
pub(crate) fn plane_question(tool: Tool) -> ValueQuestion {
    match tool {
        Tool::Rotate => question(ValueKind::Angle, "45°"),
        Tool::RegularPolygon => question(ValueKind::Corners, "5"),
        Tool::Dilate => question(ValueKind::Factor, "2"),
        Tool::Text => question(ValueKind::Text, ""),
        // Linjestykke med fast lengde og sirkel med fast radius.
        _ => question(ValueKind::Length, "3"),
    }
}

/// Spørsmålet fra et verktøy i rommet som venter på en verdi.
pub(crate) fn space_question(tool: SpaceTool) -> ValueQuestion {
    match tool {
        SpaceTool::Prism | SpaceTool::Pyramid => question(ValueKind::Height, "3"),
        _ => question(ValueKind::Length, "3"),
    }
}
