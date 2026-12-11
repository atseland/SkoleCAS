//! Konstruksjonene med kjeglesnitt: `Ellipse(F1, F2, P)`, `Kjeglesnitt(A, B, C, D, E)`,
//! `Brennpunkt(k)` og de andre. De ligger samlet i [`ConicDef`], så den felles definisjonstypen
//! får én variant.

use serde::{Deserialize, Serialize};
use skolecas_expr::msg;
use skolecas_expr::{Expr, eval_f64};

use super::{Conic, coefficients, five_points, polar};
use crate::command::Part;
use crate::construction::State;
use crate::expression::GeoEnv;
use crate::geom::Point2;
use crate::value::Line;
use crate::{GeoError, GeoValue, ObjectId, ObjectKind};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ConicDef {
    /// Ellipsen med brennpunktene `f1` og `f2` gjennom `point`.
    EllipsePoint {
        f1: ObjectId,
        f2: ObjectId,
        point: ObjectId,
    },
    /// Ellipsen med brennpunktene og den store halvaksen.
    EllipseRadius {
        f1: ObjectId,
        f2: ObjectId,
        a: Expr,
    },
    HyperbolaPoint {
        f1: ObjectId,
        f2: ObjectId,
        point: ObjectId,
    },
    /// Hyperbelen med brennpunktene og den halve hovedaksen.
    HyperbolaRadius {
        f1: ObjectId,
        f2: ObjectId,
        a: Expr,
    },
    Parabola {
        focus: ObjectId,
        directrix: ObjectId,
    },
    FivePoints {
        points: [ObjectId; 5],
    },
    /// Brennpunkt nr. `index`.
    Focus {
        conic: ObjectId,
        index: usize,
    },
    /// Toppunkt nr. `index`, se [`Conic::vertices`].
    Vertex {
        conic: ObjectId,
        index: usize,
    },
    Asymptote {
        conic: ObjectId,
        index: usize,
    },
    Directrix {
        conic: ObjectId,
        index: usize,
    },
    Axis {
        conic: ObjectId,
        index: usize,
    },
    Eccentricity {
        conic: ObjectId,
    },
    /// Polarlinjen til et punkt.
    Polar {
        point: ObjectId,
        conic: ObjectId,
    },
}

impl ConicDef {
    pub(crate) fn object_parents(&self) -> Vec<ObjectId> {
        use ConicDef as C;
        match self {
            C::EllipsePoint { f1, f2, point } | C::HyperbolaPoint { f1, f2, point } => {
                vec![*f1, *f2, *point]
            }
            C::EllipseRadius { f1, f2, .. } | C::HyperbolaRadius { f1, f2, .. } => vec![*f1, *f2],
            C::Parabola { focus, directrix } => vec![*focus, *directrix],
            C::FivePoints { points } => points.to_vec(),
            C::Focus { conic, .. }
            | C::Vertex { conic, .. }
            | C::Asymptote { conic, .. }
            | C::Directrix { conic, .. }
            | C::Axis { conic, .. }
            | C::Eccentricity { conic } => vec![*conic],
            C::Polar { point, conic } => vec![*point, *conic],
        }
    }

    pub(crate) fn expr(&self) -> Option<&Expr> {
        match self {
            ConicDef::EllipseRadius { a, .. } | ConicDef::HyperbolaRadius { a, .. } => Some(a),
            _ => None,
        }
    }

    pub(crate) fn expr_mut(&mut self) -> Option<&mut Expr> {
        match self {
            ConicDef::EllipseRadius { a, .. } | ConicDef::HyperbolaRadius { a, .. } => Some(a),
            _ => None,
        }
    }
}

/// Variantnavnet og argumentene, slik definisjonen skrives og lagres.
pub(crate) fn parts(def: &ConicDef) -> (&'static str, Vec<Part>) {
    use ConicDef as C;
    use Part::{Expr as E, Index as I, Object as O};
    match def {
        C::EllipsePoint { f1, f2, point } => ("EllipsePoint", vec![O(*f1), O(*f2), O(*point)]),
        C::EllipseRadius { f1, f2, a } => ("EllipseRadius", vec![O(*f1), O(*f2), E(a.clone())]),
        C::HyperbolaPoint { f1, f2, point } => ("HyperbolaPoint", vec![O(*f1), O(*f2), O(*point)]),
        C::HyperbolaRadius { f1, f2, a } => ("HyperbolaRadius", vec![O(*f1), O(*f2), E(a.clone())]),
        C::Parabola { focus, directrix } => ("ParabolaFocus", vec![O(*focus), O(*directrix)]),
        C::FivePoints { points } => ("ConicFivePoints", points.iter().map(|p| O(*p)).collect()),
        C::Focus { conic, index } => ("ConicFocus", vec![O(*conic), I(*index)]),
        C::Vertex { conic, index } => ("ConicVertex", vec![O(*conic), I(*index)]),
        C::Asymptote { conic, index } => ("ConicAsymptote", vec![O(*conic), I(*index)]),
        C::Directrix { conic, index } => ("ConicDirectrix", vec![O(*conic), I(*index)]),
        C::Axis { conic, index } => ("ConicAxis", vec![O(*conic), I(*index)]),
        C::Eccentricity { conic } => ("ConicEccentricity", vec![O(*conic)]),
        C::Polar { point, conic } => ("ConicPolar", vec![O(*point), O(*conic)]),
    }
}

/// Bygg definisjonen fra argumentene sortert etter slag.
pub(crate) fn assemble(
    tag: &str,
    objects: &[ObjectId],
    index: Option<usize>,
    expr: Option<Expr>,
) -> Option<ConicDef> {
    use ConicDef as C;
    let o = |i: usize| objects.get(i).copied();
    Some(match tag {
        "EllipsePoint" => C::EllipsePoint { f1: o(0)?, f2: o(1)?, point: o(2)? },
        "EllipseRadius" => C::EllipseRadius { f1: o(0)?, f2: o(1)?, a: expr? },
        "HyperbolaPoint" => C::HyperbolaPoint { f1: o(0)?, f2: o(1)?, point: o(2)? },
        "HyperbolaRadius" => C::HyperbolaRadius { f1: o(0)?, f2: o(1)?, a: expr? },
        "ParabolaFocus" => C::Parabola { focus: o(0)?, directrix: o(1)? },
        "ConicFivePoints" => C::FivePoints { points: objects.try_into().ok()? },
        "ConicFocus" => C::Focus { conic: o(0)?, index: index? },
        "ConicVertex" => C::Vertex { conic: o(0)?, index: index? },
        "ConicAsymptote" => C::Asymptote { conic: o(0)?, index: index? },
        "ConicDirectrix" => C::Directrix { conic: o(0)?, index: index? },
        "ConicAxis" => C::Axis { conic: o(0)?, index: index? },
        "ConicEccentricity" => C::Eccentricity { conic: o(0)? },
        "ConicPolar" => C::Polar { point: o(0)?, conic: o(1)? },
        _ => return None,
    })
}

/// Hvor mange løsningsnumre en kommando uten nummer prøver.
pub(crate) fn index_limit(tag: &str) -> usize {
    match tag {
        "ConicVertex" | "Intersection" => 4,
        _ => 2,
    }
}

/// Kjeglesnittet et objekt står for: et kjeglesnitt, en sirkel eller en graf som er en
/// andregradslikning (`y = x²`).
pub(crate) fn conic_of(state: &State, id: ObjectId) -> Option<Conic> {
    let object = state.objects.get(&id)?;
    match &object.value {
        GeoValue::Conic(c) => Some(c.clone()),
        GeoValue::Circle { center, radius } => Conic::circle(*center, *radius),
        GeoValue::Implicit if object.kind == ObjectKind::Equation => {
            Conic::from_coefficients(coefficients(object.effective_expr()?, &GeoEnv::new(state))?)
        }
        _ => None,
    }
}

fn need_conic(state: &State, id: ObjectId) -> Result<(), GeoError> {
    let object = state.get(id)?;
    let quadratic_graph = object.kind == ObjectKind::Equation
        && object.definition.expr().is_some_and(super::expr::is_quadratic);
    if matches!(object.kind, ObjectKind::Conic | ObjectKind::Circle) || quadratic_graph {
        Ok(())
    } else {
        Err(GeoError::WrongType { name: object.name.clone(), found: object.kind })
    }
}

/// Typen konstruksjonen gir, etter å ha sjekket argumentene.
pub(crate) fn analyze(state: &State, def: &ConicDef) -> Result<ObjectKind, GeoError> {
    use ConicDef as C;
    use ObjectKind as K;
    let need = |id: ObjectId, ok: fn(K) -> bool| -> Result<(), GeoError> {
        let o = state.get(id)?;
        if ok(o.kind) {
            Ok(())
        } else {
            Err(GeoError::WrongType { name: o.name.clone(), found: o.kind })
        }
    };
    let points = |ids: &[ObjectId]| ids.iter().try_for_each(|id| need(*id, |k| k == K::Point));
    let feature = |conic: ObjectId, index: usize, limit: usize, kind: K| {
        need_conic(state, conic)?;
        if index < limit {
            Ok(kind)
        } else {
            Err(GeoError::InvalidDefinition(msg!("geo.invalidIndex")))
        }
    };
    match def {
        C::EllipsePoint { f1, f2, point } | C::HyperbolaPoint { f1, f2, point } => {
            points(&[*f1, *f2, *point])?;
            Ok(K::Conic)
        }
        C::EllipseRadius { f1, f2, .. } | C::HyperbolaRadius { f1, f2, .. } => {
            points(&[*f1, *f2])?;
            Ok(K::Conic)
        }
        C::Parabola { focus, directrix } => {
            points(&[*focus])?;
            need(*directrix, K::is_straight)?;
            Ok(K::Conic)
        }
        C::FivePoints { points: ids } => {
            points(ids)?;
            Ok(K::Conic)
        }
        C::Focus { conic, index } => feature(*conic, *index, 2, K::Point),
        C::Vertex { conic, index } => feature(*conic, *index, 4, K::Point),
        C::Asymptote { conic, index }
        | C::Directrix { conic, index }
        | C::Axis { conic, index } => feature(*conic, *index, 2, K::Line),
        C::Eccentricity { conic } => feature(*conic, 0, 1, K::Number),
        C::Polar { point, conic } => {
            points(&[*point])?;
            need_conic(state, *conic)?;
            Ok(K::Line)
        }
    }
}

/// Verdien ut fra gjeldende verdier hos foreldrene.
pub(crate) fn evaluate(state: &State, def: &ConicDef) -> Option<GeoValue> {
    use ConicDef as C;
    let point = |id: &ObjectId| state.objects.get(id)?.value.as_point();
    let number = |e: &Expr| eval_f64(e, &GeoEnv::new(state)).ok().filter(|v| v.is_finite());
    let of = |id: &ObjectId| conic_of(state, *id);
    let nth = |points: Vec<Point2>, i: usize| points.get(i).copied().map(GeoValue::Point);
    let line = |lines: Vec<Line>, i: usize| lines.get(i).copied().map(GeoValue::Line);
    let conic = |c: Option<Conic>| c.map(GeoValue::Conic);
    match def {
        C::EllipsePoint { f1, f2, point: p } => {
            let (f1, f2, p) = (point(f1)?, point(f2)?, point(p)?);
            conic(Conic::ellipse(f1, f2, f64::midpoint(p.distance(f1), p.distance(f2))))
        }
        C::EllipseRadius { f1, f2, a } => conic(Conic::ellipse(point(f1)?, point(f2)?, number(a)?)),
        C::HyperbolaPoint { f1, f2, point: p } => {
            let (f1, f2, p) = (point(f1)?, point(f2)?, point(p)?);
            conic(Conic::hyperbola(f1, f2, (p.distance(f1) - p.distance(f2)).abs() / 2.0))
        }
        C::HyperbolaRadius { f1, f2, a } => {
            conic(Conic::hyperbola(point(f1)?, point(f2)?, number(a)?))
        }
        C::Parabola { focus, directrix } => {
            let l = state.objects.get(directrix)?.value.as_linear()?;
            conic(Conic::parabola(point(focus)?, &Line::new(l.origin, l.dir)?))
        }
        C::FivePoints { points: ids } => {
            let mut found = [Point2::new(0.0, 0.0); 5];
            for (slot, id) in found.iter_mut().zip(ids) {
                *slot = point(id)?;
            }
            conic(five_points(found))
        }
        C::Focus { conic, index } => nth(of(conic)?.foci(), *index),
        C::Vertex { conic, index } => nth(of(conic)?.vertices(), *index),
        C::Asymptote { conic, index } => line(of(conic)?.asymptotes(), *index),
        C::Directrix { conic, index } => line(of(conic)?.directrices(), *index),
        C::Axis { conic, index } => line(of(conic)?.axes(), *index),
        C::Eccentricity { conic } => of(conic)?.eccentricity().map(GeoValue::Number),
        C::Polar { point: p, conic } => polar(&of(conic)?, point(p)?).map(GeoValue::Line),
    }
}

/// Hvor mange løsninger en egenskap (brennpunkter, toppunkter …) har akkurat nå. `None` for
/// andre definisjoner.
pub(crate) fn solution_count(state: &State, def: &ConicDef) -> Option<usize> {
    use ConicDef as C;
    let (conic, count): (&ObjectId, fn(&Conic) -> usize) = match def {
        C::Focus { conic, .. } => (conic, |c| c.foci().len()),
        C::Vertex { conic, .. } => (conic, |c| c.vertices().len()),
        C::Asymptote { conic, .. } => (conic, |c| c.asymptotes().len()),
        C::Directrix { conic, .. } => (conic, |c| c.directrices().len()),
        C::Axis { conic, .. } => (conic, |c| c.axes().len()),
        _ => return None,
    };
    Some(conic_of(state, *conic).map_or(0, |c| count(&c)))
}

/// Antall tangenter fra punktet: én når det ligger på kurven.
pub(crate) fn tangent_count(state: &State, point: ObjectId, conic: ObjectId) -> usize {
    let on = || {
        let p = state.objects.get(&point)?.value.as_point()?;
        match state.objects.get(&conic)?.value {
            GeoValue::Conic(ref c) => Some(super::solve::is_on(c, p)),
            _ => None,
        }
    };
    if on() == Some(true) { 1 } else { 2 }
}
