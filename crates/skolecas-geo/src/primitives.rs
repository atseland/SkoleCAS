//! Tegnbare former i verdenskoordinater. Tegneren transformerer til skjerm og klipper uendelige
//! linjer.

use std::f64::consts::FRAC_PI_4;

use serde::{Deserialize, Serialize};

use crate::{Construction, GeoObject, GeoValue, ObjectId, Point2, Style, Vec2};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Point {
        position: Point2,
    },
    /// Uendelig linje; `direction` er en enhetsvektor.
    Line {
        point: Point2,
        direction: Vec2,
    },
    Ray {
        origin: Point2,
        direction: Vec2,
    },
    Segment {
        from: Point2,
        to: Point2,
    },
    /// Linjestykke med pil i `to`.
    Vector {
        from: Point2,
        to: Point2,
    },
    Circle {
        center: Point2,
        radius: f64,
    },
    /// Lukket, fylt mangekant.
    Polygon {
        points: Vec<Point2>,
    },
    /// Vinkelmarkør; `start` og `sweep` (mot klokka) i radianer. Radien velges av tegneren.
    Angle {
        vertex: Point2,
        start: f64,
        sweep: f64,
    },
    // --- conic ---
    /// Kjeglesnitt; tegneren deler det opp med [`crate::Conic::polylines`].
    Conic {
        conic: crate::Conic,
    },
    // --- locus ---
    /// Polylinjer, f.eks. et geometrisk sted.
    Path {
        lines: Vec<Vec<Point2>>,
    },
    // --- dynamics ---
    /// Sirkelbue eller sektor.
    Arc {
        arc: crate::ArcValue,
    },
}

/// Etikett med ankerpunkt i verdenskoordinater; tegneren legger på avstand i piksler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub text: String,
    pub anchor: Point2,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeoPrimitive {
    /// `None` for forhåndsvisning.
    pub id: Option<ObjectId>,
    pub shape: Shape,
    pub label: Option<Label>,
    pub style: Style,
}

/// Formen og etikettankeret til en verdi. Tall, funksjoner og udefinerte verdier tegnes ikke her.
fn shape(value: &GeoValue) -> Option<(Shape, Point2)> {
    Some(match value {
        GeoValue::Point(p) => (Shape::Point { position: *p }, *p),
        GeoValue::Line(l) => {
            (Shape::Line { point: l.origin, direction: l.dir.unit()? }, l.origin + l.dir * 0.5)
        }
        GeoValue::Ray { origin, dir } => {
            (Shape::Ray { origin: *origin, direction: dir.unit()? }, *origin + *dir * 0.5)
        }
        GeoValue::Segment { start, end } => {
            (Shape::Segment { from: *start, to: *end }, start.midpoint(*end))
        }
        GeoValue::Vector { start, end } => {
            (Shape::Vector { from: *start, to: *end }, start.midpoint(*end))
        }
        GeoValue::Circle { center, radius } => (
            Shape::Circle { center: *center, radius: *radius },
            *center + Point2::polar(FRAC_PI_4) * *radius,
        ),
        GeoValue::Polygon(points) => {
            let sum = points.iter().fold(Point2::new(0.0, 0.0), |acc, p| acc + *p);
            (Shape::Polygon { points: points.clone() }, sum * (1.0 / points.len() as f64))
        }
        // --- conic ---
        GeoValue::Conic(c) => {
            let anchor = c.point_at(FRAC_PI_4)?;
            (Shape::Conic { conic: c.clone() }, anchor)
        }
        GeoValue::Angle(a) => {
            let arc = a.arc?;
            (Shape::Angle { vertex: arc.vertex, start: arc.start, sweep: a.radians }, arc.vertex)
        }
        // --- dynamics ---
        GeoValue::Arc(a) => (Shape::Arc { arc: *a }, a.at(0.5)),
        // --- locus ---
        GeoValue::Locus(lines) => {
            let longest = lines.iter().max_by_key(|l| l.len())?;
            let anchor = *longest.get(longest.len() / 8)?;
            (Shape::Path { lines: lines.clone() }, anchor)
        }
        GeoValue::Number(_)
        | GeoValue::Function
        | GeoValue::Implicit
        | GeoValue::Curve { .. }
        | GeoValue::List(_)
        | GeoValue::Text(_)
        // --- 3d --- tegnes av `Construction::space_items`.
        | GeoValue::Space(_)
        // --- matrix ---
        | GeoValue::Matrix(_)
        | GeoValue::Undefined => return None,
    })
}

/// Tegnerekkefølgen innen et lag: flater nederst, punkter øverst.
fn depth(shape: &Shape) -> u8 {
    match shape {
        Shape::Polygon { .. } => 0,
        Shape::Angle { .. } => 1,
        Shape::Line { .. } | Shape::Ray { .. } | Shape::Circle { .. } => 2,
        // --- conic ---
        Shape::Conic { .. } => 2,
        // --- locus ---
        Shape::Path { .. } => 2,
        // --- dynamics ---
        Shape::Arc { arc } if arc.sector => 0,
        Shape::Arc { .. } => 2,
        Shape::Segment { .. } | Shape::Vector { .. } => 3,
        Shape::Point { .. } => 4,
    }
}

pub(crate) fn primitive(object: &GeoObject) -> Option<GeoPrimitive> {
    if !object.style.visible {
        return None;
    }
    of_value(object, &object.value)
}

fn of_value(object: &GeoObject, value: &GeoValue) -> Option<GeoPrimitive> {
    let (shape, anchor) = shape(value)?;
    Some(GeoPrimitive {
        id: Some(object.id),
        shape,
        label: object.style.label_visible.then(|| Label { text: object.name.clone(), anchor }),
        style: object.style.clone(),
    })
}

/// Alle formene til et synlig objekt; en liste gir ett punkt per element som er et punkt.
fn primitives_of(object: &GeoObject) -> Vec<GeoPrimitive> {
    match &object.value {
        GeoValue::List(items) if object.style.visible => items
            .iter()
            .filter_map(|v| of_value(object, v))
            .map(|p| GeoPrimitive { label: None, ..p })
            .collect(),
        _ => primitive(object).into_iter().collect(),
    }
}

pub(crate) fn sort(primitives: &mut [GeoPrimitive]) {
    primitives.sort_by_key(|p| (p.style.layer, depth(&p.shape), p.id));
}

impl Construction {
    // --- dynamics ---
    /// Formene til ett objekt, slik det står nå.
    pub fn primitives_of(&self, id: ObjectId) -> Vec<GeoPrimitive> {
        let mut found = self.get(id).map(primitives_of).unwrap_or_default();
        self.paint(&mut found);
        found
    }

    /// Gi formene de dynamiske fargene.
    fn paint(&self, primitives: &mut [GeoPrimitive]) {
        for p in primitives {
            if p.style.look.color_rule.is_some()
                && let Some(color) = p.id.and_then(|id| self.color_of(id))
            {
                p.style.color = color;
            }
        }
    }

    /// Alle synlige, definerte objekter som tegnbare former, i tegnerekkefølge. Funksjoner og
    /// andre samplede objekter fås fra [`Construction::curves`].
    pub fn primitives(&self) -> Vec<GeoPrimitive> {
        let (lists, others): (Vec<_>, Vec<_>) = self
            .objects()
            .filter(|o| self.is_shown(o.id))
            .partition(|o| matches!(o.value, GeoValue::List(_)));
        let mut out: Vec<GeoPrimitive> = others.into_iter().flat_map(primitives_of).collect();
        // --- lists --- et ledd som allerede tegnes av et eget objekt, tegnes ikke en gang til:
        // kopien ville ligget oppå punktet og tatt pekeren fra det.
        let copies: Vec<GeoPrimitive> = lists
            .into_iter()
            .flat_map(primitives_of)
            .filter(|p| !out.iter().any(|own| own.shape == p.shape))
            .collect();
        out.extend(copies);
        // --- dynamics ---
        self.paint(&mut out);
        sort(&mut out);
        out
    }
}
