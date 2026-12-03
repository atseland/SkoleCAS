//! Hvordan objekter er konstruert.

use std::fmt;

use serde::{Deserialize, Serialize};
use skolecas_expr::Expr;

use crate::ObjectId;

/// Den statiske typen til et objekt. Den følger av definisjonen og er den samme også når verdien
/// er udefinert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ObjectKind {
    Point,
    Line,
    Segment,
    Ray,
    Circle,
    Polygon,
    Vector,
    Number,
    Angle,
    /// Funksjon av én eller flere variabler.
    Function,
    /// Implisitt kurve gitt ved en likning i `x` og `y`. Lineære likninger er [`Self::Line`].
    Equation,
    /// Området gitt ved en ulikhet i `x` og `y`.
    Inequality,
    /// Parameterkurve.
    Curve,
    /// Liste av tall og punkter.
    List,
    Text,
    // --- 3d --- (uttrykk og kommandoer tolket i `space`)
    Point3,
    Vector3,
    Line3,
    Segment3,
    Plane,
    Sphere,
    Circle3,
    Polygon3,
    Solid,
    /// Flate `z = f(x, y)`, implisitt flate eller parameterflate.
    Surface,
    Curve3,
    // --- conic ---
    /// Kjeglesnitt; undertypen (ellipse, hyperbel …) følger verdien.
    Conic,
    // --- matrix ---
    Matrix,
    // --- locus ---
    /// Geometrisk sted: banen til et punkt.
    Locus,
    // --- dynamics ---
    /// Sirkelbue.
    Arc,
    /// Sirkelsektor.
    Sector,
}

impl ObjectKind {
    /// Linje, stråle eller linjestykke.
    pub fn is_straight(self) -> bool {
        matches!(self, ObjectKind::Line | ObjectKind::Segment | ObjectKind::Ray)
    }

    /// Har en retning: rette kurver og vektorer.
    pub fn has_direction(self) -> bool {
        self.is_straight() || self == ObjectKind::Vector
    }

    /// Kan inngå i skjæringer.
    pub fn is_intersectable(self) -> bool {
        self.is_straight()
            || self == ObjectKind::Circle
            // --- dynamics ---
            || self == ObjectKind::Arc
            // --- conic ---
            || self == ObjectKind::Conic
    }

    /// Kan bære et punkt.
    pub fn is_path(self) -> bool {
        self.is_intersectable() || matches!(self, ObjectKind::Polygon | ObjectKind::Sector)
    }

    /// Kan speiles, roteres, parallellforskyves og skaleres.
    pub fn is_transformable(self) -> bool {
        self.is_intersectable()
            || matches!(self, ObjectKind::Point | ObjectKind::Polygon | ObjectKind::Vector)
            // --- dynamics ---
            || self == ObjectKind::Sector
    }

    /// Kan være en graf `y = f(x)`. For funksjoner og likninger avgjør definisjonen det endelig.
    pub fn may_be_graph(self) -> bool {
        matches!(self, ObjectKind::Function | ObjectKind::Equation)
    }

    /// Tegnes ved sampling, ikke som en geometrisk form.
    pub fn is_sampled(self) -> bool {
        matches!(
            self,
            ObjectKind::Function
                | ObjectKind::Equation
                | ObjectKind::Inequality
                | ObjectKind::Curve
        )
    }

    /// Kan brukes direkte som tall i uttrykk.
    pub fn is_numeric(self) -> bool {
        matches!(self, ObjectKind::Number | ObjectKind::Angle | ObjectKind::Segment)
    }
}

impl fmt::Display for ObjectKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ObjectKind::Point => "et punkt",
            ObjectKind::Line => "en linje",
            ObjectKind::Segment => "et linjestykke",
            ObjectKind::Ray => "en stråle",
            ObjectKind::Circle => "en sirkel",
            ObjectKind::Polygon => "en mangekant",
            ObjectKind::Vector => "en vektor",
            ObjectKind::Number => "et tall",
            ObjectKind::Angle => "en vinkel",
            ObjectKind::Function => "en funksjon",
            ObjectKind::Equation => "en likning",
            ObjectKind::Inequality => "en ulikhet",
            ObjectKind::Curve => "en parameterkurve",
            ObjectKind::List => "en liste",
            ObjectKind::Text => "en tekst",
            // --- 3d ---
            ObjectKind::Point3 => "et punkt i rommet",
            ObjectKind::Vector3 => "en vektor i rommet",
            ObjectKind::Line3 => "en linje i rommet",
            ObjectKind::Segment3 => "et linjestykke i rommet",
            ObjectKind::Plane => "et plan",
            ObjectKind::Sphere => "en kule",
            ObjectKind::Circle3 => "en sirkel i rommet",
            ObjectKind::Polygon3 => "en mangekant i rommet",
            ObjectKind::Solid => "en romfigur",
            ObjectKind::Surface => "en flate",
            ObjectKind::Curve3 => "en romkurve",
            // --- conic ---
            ObjectKind::Conic => "et kjeglesnitt",
            // --- matrix ---
            ObjectKind::Matrix => "en matrise",
            // --- locus ---
            ObjectKind::Locus => "et geometrisk sted",
            // --- dynamics ---
            ObjectKind::Arc => "en sirkelbue",
            ObjectKind::Sector => "en sektor",
        })
    }
}

/// Definisjonen av et objekt. Uttrykk viser til andre objekter med navn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Definition {
    FreePoint {
        x: f64,
        y: f64,
    },
    /// Punkt bundet til en kurve. `param` er: linje/stråle/linjestykke: `t` i `origin + t·dir`
    /// (linjestykke 0–1, stråle ≥ 0); sirkel: retningsvinkel; mangekant: andel av omkretsen.
    PointOnObject {
        object: ObjectId,
        param: f64,
    },
    /// Skjæringspunkt nr. `index`, se [`crate::geom::linear_circle`] og
    /// [`crate::geom::circle_circle`] for rekkefølgen.
    Intersection {
        a: ObjectId,
        b: ObjectId,
        index: usize,
    },
    Midpoint {
        a: ObjectId,
        b: ObjectId,
    },
    /// Midtpunktet på et linjestykke eller sentrum i en sirkel.
    Center {
        object: ObjectId,
    },
    /// Punkt i gitt avstand fra `from`, i retningen `angle` (kan dras rundt).
    PointAtDistance {
        from: ObjectId,
        length: Expr,
        angle: f64,
    },
    LineThrough {
        a: ObjectId,
        b: ObjectId,
    },
    Segment {
        a: ObjectId,
        b: ObjectId,
    },
    Ray {
        start: ObjectId,
        through: ObjectId,
    },
    Vector {
        from: ObjectId,
        to: ObjectId,
    },
    Parallel {
        line: ObjectId,
        point: ObjectId,
    },
    Perpendicular {
        line: ObjectId,
        point: ObjectId,
    },
    PerpendicularBisector {
        a: ObjectId,
        b: ObjectId,
    },
    SegmentBisector {
        segment: ObjectId,
    },
    /// Halveringslinjen til vinkelen mot klokka fra `vertex→a` til `vertex→c`.
    AngleBisector {
        a: ObjectId,
        vertex: ObjectId,
        c: ObjectId,
    },
    CircleCenterPoint {
        center: ObjectId,
        through: ObjectId,
    },
    CircleCenterRadius {
        center: ObjectId,
        radius: Expr,
    },
    CircleThreePoints {
        a: ObjectId,
        b: ObjectId,
        c: ObjectId,
    },
    Polygon {
        points: Vec<ObjectId>,
    },
    /// Regulær `n`-kant med `a→b` som første side, orientert mot klokka.
    RegularPolygon {
        a: ObjectId,
        b: ObjectId,
        n: u32,
    },
    /// Hjørne nr. `index` (fra 0) i en mangekant.
    PolygonVertex {
        polygon: ObjectId,
        index: usize,
    },
    /// Tangent nr. `index` (0 eller 1) fra et punkt til en sirkel.
    Tangent {
        point: ObjectId,
        circle: ObjectId,
        index: usize,
    },
    /// Speiling om et punkt eller en rett kurve.
    Reflect {
        object: ObjectId,
        mirror: ObjectId,
    },
    /// Rotasjon mot klokka; vinkelen er i radianer (`45°` regnes om av evaluatoren).
    Rotate {
        object: ObjectId,
        center: ObjectId,
        angle: Expr,
    },
    Translate {
        object: ObjectId,
        vector: ObjectId,
    },
    Dilate {
        object: ObjectId,
        center: ObjectId,
        factor: Expr,
    },
    /// Avstand mellom to punkter, eller mellom et punkt og en rett kurve.
    Distance {
        a: ObjectId,
        b: ObjectId,
    },
    /// Vinkelen mot klokka fra `vertex→a` til `vertex→c`.
    Angle {
        a: ObjectId,
        vertex: ObjectId,
        c: ObjectId,
    },
    /// Arealet av en mangekant eller sirkel.
    Area {
        object: ObjectId,
    },
    Slope {
        line: ObjectId,
    },
    /// Halveringslinje nr. `index` (0 eller 1) for vinklene mellom to rette linjer.
    LineBisector {
        a: ObjectId,
        b: ObjectId,
        index: usize,
    },
    /// Nullpunkt nr. `index` (sortert etter `x`) for grafen `object` i `[from, to]`.
    Root {
        object: ObjectId,
        index: usize,
        from: f64,
        to: f64,
    },
    /// Ekstremalpunkt nr. `index` for grafen `object` i `[from, to]`.
    Extremum {
        object: ObjectId,
        index: usize,
        from: f64,
        to: f64,
    },
    /// Skjæringen mellom grafen `object` og y-aksen.
    YIntercept {
        object: ObjectId,
    },
    /// Skjæringspunkt nr. `index` (sortert etter `x`) mellom grafen `a` og `b`, som er en graf,
    /// en rett kurve eller en sirkel, i `[from, to]`.
    GraphIntersection {
        a: ObjectId,
        b: ObjectId,
        index: usize,
        from: f64,
        to: f64,
    },
    /// Tall, avhengig punkt (`(x(A), 2)`), funksjon (`Expr::Assign` med parametre), likning,
    /// ulikhet, parameterkurve (`Kurve(…)`), liste eller tekst.
    Expression(Expr),
    // --- conic ---
    /// Konstruksjonene med kjeglesnitt.
    Conic(crate::ConicDef),
    // --- inline ---
    /// En kommando med argumenter skrevet rett inn, `Linje((0, 2), (1, 2))`.
    Inline(crate::InlineDef),
    // --- locus ---
    /// Banen til `point` mens `driver` (et punkt på et objekt eller en glider) går gjennom alle
    /// verdiene sine.
    Locus {
        point: ObjectId,
        driver: ObjectId,
    },
    // --- dynamics ---
    /// Trekantens merkepunkter, buer, sektorer og passer.
    Shape(crate::ShapeDef),
}

impl Definition {
    /// Hvor mange argumenter til slutt i kommandoen som er intervallet et grafpunkt søkes i. Søk
    /// på hele tallinja lagres uten intervall.
    pub fn interval_arguments(&self) -> usize {
        match self {
            Definition::Root { from, to, .. }
            | Definition::Extremum { from, to, .. }
            | Definition::GraphIntersection { from, to, .. } => {
                if crate::search::is_whole(*from, *to) { 0 } else { 2 }
            }
            // --- inline ---
            Definition::Inline(d) => d.interval_arguments(),
            _ => 0,
        }
    }

    /// Objektene definisjonen viser til med id (ikke navnene inne i uttrykk).
    pub fn object_parents(&self) -> Vec<ObjectId> {
        use Definition::*;
        match self {
            FreePoint { .. } | Expression(_) => Vec::new(),
            PointOnObject { object, .. }
            | Center { object }
            | Area { object }
            | Root { object, .. }
            | Extremum { object, .. }
            | YIntercept { object } => vec![*object],
            PointAtDistance { from, .. } => vec![*from],
            Intersection { a, b, .. }
            | Midpoint { a, b }
            | LineThrough { a, b }
            | Segment { a, b }
            | PerpendicularBisector { a, b }
            | RegularPolygon { a, b, .. }
            | LineBisector { a, b, .. }
            | GraphIntersection { a, b, .. }
            | Distance { a, b } => vec![*a, *b],
            Ray { start, through } => vec![*start, *through],
            Vector { from, to } => vec![*from, *to],
            Parallel { line, point } | Perpendicular { line, point } => vec![*line, *point],
            SegmentBisector { segment } => vec![*segment],
            AngleBisector { a, vertex, c } | Angle { a, vertex, c } => vec![*a, *vertex, *c],
            CircleCenterPoint { center, through } => vec![*center, *through],
            CircleCenterRadius { center, .. } => vec![*center],
            CircleThreePoints { a, b, c } => vec![*a, *b, *c],
            Polygon { points } => points.clone(),
            PolygonVertex { polygon, .. } => vec![*polygon],
            Tangent { point, circle, .. } => vec![*point, *circle],
            Reflect { object, mirror } => vec![*object, *mirror],
            Rotate { object, center, .. } | Dilate { object, center, .. } => {
                vec![*object, *center]
            }
            Translate { object, vector } => vec![*object, *vector],
            Slope { line } => vec![*line],
            // --- conic ---
            Conic(def) => def.object_parents(),
            // --- inline --- henvisningene står som navn i argumentene.
            Inline(_) => Vec::new(),
            // --- locus ---
            Locus { point, driver } => vec![*point, *driver],
            // --- dynamics ---
            Shape(def) => def.object_parents(),
        }
    }

    /// Uttrykket i definisjonen, hvis den har et.
    pub fn expr(&self) -> Option<&Expr> {
        use Definition::*;
        match self {
            PointAtDistance { length: e, .. }
            | CircleCenterRadius { radius: e, .. }
            | Rotate { angle: e, .. }
            | Dilate { factor: e, .. }
            | Expression(e) => Some(e),
            // --- conic ---
            Conic(def) => def.expr(),
            // --- inline ---
            Inline(def) => Some(&def.args),
            _ => None,
        }
    }

    pub(crate) fn expr_mut(&mut self) -> Option<&mut Expr> {
        use Definition::*;
        match self {
            PointAtDistance { length: e, .. }
            | CircleCenterRadius { radius: e, .. }
            | Rotate { angle: e, .. }
            | Dilate { factor: e, .. }
            | Expression(e) => Some(e),
            // --- conic ---
            Conic(def) => def.expr_mut(),
            // --- inline ---
            Inline(def) => Some(&mut def.args),
            _ => None,
        }
    }
}
