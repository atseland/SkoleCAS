//! Hva hvert verktøy tar imot, klikk for klikk.

use super::Tool;
use super::resolve::{Pick, can_intersect};
use crate::ObjectKind;

/// Hva neste klikk kan være.
#[derive(Debug, Clone, Copy)]
pub enum Slot {
    /// Et punkt; opprettes om nødvendig.
    Point,
    /// Et eksisterende objekt av riktig type.
    Object(fn(ObjectKind) -> bool),
    /// Et eksisterende objekt av riktig type, ellers et punkt.
    ObjectOrPoint(fn(ObjectKind) -> bool),
}

/// Hva neste klikk bør være, grovt, til veiledningen i grensesnittet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextPick {
    Point,
    Object,
    /// Et eksisterende objekt eller et punkt.
    Either,
}

impl From<Slot> for NextPick {
    fn from(slot: Slot) -> Self {
        match slot {
            Slot::Point => NextPick::Point,
            Slot::Object(_) => NextPick::Object,
            Slot::ObjectOrPoint(_) => NextPick::Either,
        }
    }
}

fn is_circle(k: ObjectKind) -> bool {
    // Tangentverktøyet virker på begge.
    matches!(k, ObjectKind::Circle | ObjectKind::Conic)
}

fn is_vector(k: ObjectKind) -> bool {
    k == ObjectKind::Vector
}

fn has_midpoint(k: ObjectKind) -> bool {
    matches!(k, ObjectKind::Segment | ObjectKind::Circle | ObjectKind::Conic)
}

fn has_endpoints(k: ObjectKind) -> bool {
    matches!(k, ObjectKind::Segment | ObjectKind::Vector)
}

fn has_area(k: ObjectKind) -> bool {
    matches!(k, ObjectKind::Polygon | ObjectKind::Circle | ObjectKind::Conic | ObjectKind::Sector)
}

impl Tool {
    pub(super) fn needs_value(self) -> bool {
        matches!(
            self,
            Tool::SegmentFixedLength
                | Tool::RegularPolygon
                | Tool::CircleCenterRadius
                | Tool::Rotate
                | Tool::Dilate
                | Tool::Text
        )
    }

    /// Hva neste klikk kan være, gitt valgene så langt. `None` når verktøyet ikke tar flere.
    pub(super) fn slot(self, picks: &[Pick]) -> Option<Slot> {
        use ObjectKind as K;
        use Slot::{Object, ObjectOrPoint, Point};
        use Tool as T;

        let first = picks.first().map(|p| p.kind);
        let count = picks.len();
        match (self, count) {
            (T::Move | T::Slider, _) => None,
            (T::Point, 0) => Some(Point),
            (T::PointOnObject, 0) => Some(Object(K::is_path)),
            (T::Intersect, 0 | 1) => Some(Object(can_intersect)),
            (T::Midpoint, 0) => Some(ObjectOrPoint(has_midpoint)),
            (T::Midpoint, 1) if first == Some(K::Point) => Some(Point),
            (T::Line | T::Segment | T::Ray | T::Vector, 0 | 1) => Some(Point),
            (T::CircleCenterPoint | T::RegularPolygon, 0 | 1) => Some(Point),
            (T::SegmentFixedLength | T::CircleCenterRadius, 0) => Some(Point),
            (T::Parallel | T::Perpendicular, 0) => Some(ObjectOrPoint(K::has_direction)),
            (T::Parallel | T::Perpendicular, 1) if first == Some(K::Point) => {
                Some(Object(K::has_direction))
            }
            (T::Parallel | T::Perpendicular, 1) => Some(Point),
            (T::PerpBisector, 0) => Some(ObjectOrPoint(has_endpoints)),
            (T::PerpBisector, 1) if first == Some(K::Point) => Some(Point),
            (T::AngleBisector, 0) => Some(ObjectOrPoint(K::is_straight)),
            (T::AngleBisector, 1) if first == Some(K::Point) => Some(Point),
            (T::AngleBisector, 1) => Some(Object(K::is_straight)),
            (T::AngleBisector, 2) if first == Some(K::Point) => Some(Point),
            (T::Angle | T::Circle3Points, 0..=2) => Some(Point),
            (T::Tangents, 0) => Some(ObjectOrPoint(is_circle)),
            (T::Tangents, 1) if first == Some(K::Point) => Some(Object(is_circle)),
            (T::Tangents, 1) => Some(Point),
            (T::Polygon, _) => Some(Point),
            (T::Distance, 0) => Some(ObjectOrPoint(K::is_straight)),
            (T::Distance, 1) if first == Some(K::Point) => Some(ObjectOrPoint(K::is_straight)),
            (T::Distance, 1) => Some(Point),
            (T::Area, 0) => Some(Object(has_area)),
            (T::Slope, 0) => Some(Object(K::has_direction)),
            (T::Reflect | T::Rotate | T::Translate | T::Dilate, 0) => {
                Some(Object(K::is_transformable))
            }
            (T::Reflect, 1) => Some(ObjectOrPoint(K::is_straight)),
            (T::Rotate | T::Dilate, 1) => Some(Point),
            (T::Translate, 1) => Some(Object(is_vector)),
            (T::Ellipse | T::Hyperbola, 0..=2) => Some(Point),
            (T::ConicFivePoints, 0..=4) => Some(Point),
            (T::Locus, 0 | 1) => Some(Object(|k| k == K::Point)),
            (
                T::Median
                | T::Circumcenter
                | T::Incenter
                | T::Incircle
                | T::Arc
                | T::ArcThrough
                | T::Sector
                | T::SectorThrough,
                0..=2,
            ) => Some(Point),
            (T::Semicircle, 0 | 1) => Some(Point),
            (T::Centroid, 0) => Some(ObjectOrPoint(|k| k == K::Polygon)),
            (T::Centroid, 1 | 2) if first == Some(K::Point) => Some(Point),
            (T::Compass, 0) => Some(ObjectOrPoint(|k| k == K::Segment)),
            (T::Compass, 1) => Some(Point),
            (T::Compass, 2) if first == Some(K::Point) => Some(Point),
            (T::Text, 0) => Some(Point),
            (T::Parabola, 0) => Some(ObjectOrPoint(K::is_straight)),
            (T::Parabola, 1) if first == Some(K::Point) => Some(Object(K::is_straight)),
            (T::Parabola, 1) => Some(Point),
            _ => None,
        }
    }
}
