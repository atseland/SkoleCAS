//! Verktøyene på verktøylinja i planet.
//!
//! Klikk samles opp som «valg» i økten. Nye punkter opprettes først når verktøyet har alt det
//! trenger, så et avbrutt verktøy etterlater ingenting, og hele resultatet blir ett angresteg.
//! `slots` sier hva hvert verktøy tar imot, `resolve` hva et klikk traff, og `build` hva valgene
//! blir til; selve tilstandsmaskinen deles med de andre klikkverktøyene (`picks`), og klikkgangen
//! i planet med de egne verktøyene ([`PlaneRules`]).

use serde::{Deserialize, Serialize};

use crate::{ObjectId, Point2};

mod build;
mod resolve;
mod session;
mod slots;

pub use resolve::Pick;
pub(crate) use session::DEFAULT_VIEW;
pub use session::{PlaneRules, ToolSession};
pub use slots::{NextPick, Slot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tool {
    /// Flytting håndteres av kalleren med [`Construction::drag_point`] og `drag_object`.
    Move,
    Point,
    PointOnObject,
    Intersect,
    Midpoint,
    Line,
    Segment,
    /// Startpunkt og en lengde.
    SegmentFixedLength,
    Ray,
    Vector,
    Parallel,
    Perpendicular,
    PerpBisector,
    /// Tre punkter (det midterste er toppunktet), eller to rette linjer.
    AngleBisector,
    Tangents,
    /// Klikk hjørnene og avslutt på det første.
    Polygon,
    /// To punkter og antall hjørner.
    RegularPolygon,
    CircleCenterPoint,
    CircleCenterRadius,
    Circle3Points,
    /// Tre punkter; det midterste er toppunktet.
    Angle,
    Distance,
    Area,
    Slope,
    /// Objekt, deretter speilingslinje eller -punkt.
    Reflect,
    /// Objekt, sentrum og vinkel.
    Rotate,
    /// Objekt, deretter vektor.
    Translate,
    /// Objekt, sentrum og faktor.
    Dilate,
    Slider,
    /// To brennpunkter og et punkt på kurven.
    Ellipse,
    Hyperbola,
    /// Brennpunkt og styrelinje, i valgfri rekkefølge.
    Parabola,
    ConicFivePoints,
    /// Punktet som skal tegne stedet, deretter punktet på et objekt som flyttes.
    Locus,
    /// Hjørnet medianen går fra, deretter de to andre.
    Median,
    /// En mangekant, eller tre hjørner.
    Centroid,
    Circumcenter,
    Incenter,
    Incircle,
    /// Sentrum, startpunkt og et punkt i retningen buen ender.
    Arc,
    ArcThrough,
    Sector,
    SectorThrough,
    Semicircle,
    /// Et linjestykke eller to punkter som gir radien, deretter sentrum.
    Compass,
    /// Et punkt eller et sted i planet, deretter teksten.
    Text,
}

/// Et klikk der kalleren selv har bestemt hva som ble truffet.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Click {
    pub target: Option<ObjectId>,
    pub position: Point2,
}

impl Click {
    pub fn at(x: f64, y: f64) -> Click {
        Click { target: None, position: Point2::new(x, y) }
    }

    pub fn on(target: ObjectId, x: f64, y: f64) -> Click {
        Click { target: Some(target), position: Point2::new(x, y) }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ToolOutcome {
    /// Klikket kunne ikke brukes.
    Ignored,
    /// Klikket er registrert; verktøyet venter på flere.
    Pending,
    /// Alle klikk er gjort; kall [`ToolSession::provide_value`] (lengde, radius, vinkel eller
    /// antall hjørner).
    NeedsValue,
    /// Nye objekter, inkludert punkter som ble laget av klikkene.
    Created(Vec<ObjectId>),
}
