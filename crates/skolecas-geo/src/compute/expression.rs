//! Verdien til et uttrykksobjekt, tolket etter typen objektet har.

use skolecas_expr::{Expr, eval_f64};

use super::radians;
use crate::conic;
use crate::expression::{self, GeoEnv};
use crate::geom::Point2;
use crate::polynomial;
use crate::{AngleValue, GeoValue, Line, ObjectKind};
use crate::{lists, vectors};

/// Linjen `lhs = rhs`, eller `None` når den degenererer (`0x = 1`).
fn equation_line(lhs: &Expr, rhs: &Expr, env: &GeoEnv<'_>) -> Option<Line> {
    let l = polynomial::linear(lhs, env)?;
    let r = polynomial::linear(rhs, env)?;
    let mut k = [l[0] - r[0], l[1] - r[1], l[2] - r[2]];
    // Retningen peker mot høyre, og oppover for loddrette linjer.
    if k[1] < 0.0 || (k[1] == 0.0 && k[0] > 0.0) {
        k = k.map(|v| -v);
    }
    let [a, b, c] = k;
    if !k.iter().all(|v| v.is_finite()) || (a == 0.0 && b == 0.0) {
        return None;
    }
    let origin = if b != 0.0 { Point2::new(0.0, -c / b) } else { Point2::new(-c / a, 0.0) };
    Line::new(origin, Point2::new(b, -a))
}

/// Kan et objekt av typen `kind` ha verdien? Tall og punkter er de leddene typen ikke kan sees av
/// uten verdien.
fn fits(kind: ObjectKind, value: &GeoValue) -> bool {
    match value {
        GeoValue::Number(_) => kind.is_numeric(),
        GeoValue::Point(_) => kind == ObjectKind::Point,
        GeoValue::Undefined => true,
        _ => !kind.is_numeric() && kind != ObjectKind::Point,
    }
}

pub(super) fn value(kind: ObjectKind, expr: &Expr, env: &GeoEnv<'_>) -> Option<GeoValue> {
    // Lister og vektorregning.
    if let Some(value) = lists::value(env.state(), expr) {
        // `Element(l, n)` i en blandet liste kan peke på et ledd av en annen type enn den
        // objektet fikk da det ble laget; da er det udefinert.
        return fits(kind, &value).then_some(value);
    }
    if matches!(kind, ObjectKind::Point | ObjectKind::Vector)
        && let Some(value) = vectors::value(env.state(), expr)
    {
        return Some(value);
    }
    let eval = |e: &Expr| eval_f64(&vectors::scalar(env.state(), e), env).ok();
    let pair = |items: &[Expr]| Some(Point2::new(eval(items.first()?)?, eval(items.get(1)?)?));
    Some(match (kind, expr) {
        (ObjectKind::Function, _) => GeoValue::Function,
        (ObjectKind::Point, Expr::Tuple(items)) => GeoValue::Point(pair(items)?),
        (ObjectKind::Text, Expr::Text(text)) => GeoValue::Text(text.clone()),
        (ObjectKind::Text, _) => GeoValue::Text(expression::text_parts(expr)?.text.to_owned()),
        (ObjectKind::Line, Expr::Equation { lhs, rhs }) => {
            GeoValue::Line(equation_line(lhs, rhs, env)?)
        }
        (ObjectKind::Equation | ObjectKind::Inequality, _) => GeoValue::Implicit,
        (ObjectKind::Conic, _) => {
            GeoValue::Conic(crate::Conic::from_coefficients(conic::coefficients(expr, env)?)?)
        }
        (ObjectKind::Matrix, Expr::Matrix(rows)) => GeoValue::Matrix(
            rows.iter()
                .map(|r| r.iter().map(eval).collect::<Option<Vec<_>>>())
                .collect::<Option<_>>()?,
        ),
        (ObjectKind::Matrix, _) => return None,
        (ObjectKind::Curve, e) if crate::ode::is_call(e) => {
            let (from, to) = crate::ode::range(env, e)?;
            GeoValue::Curve { from, to }
        }
        (ObjectKind::Curve, _) => {
            let c = expression::curve_parts(expr)?;
            let (from, to) = (eval(c.from)?, eval(c.to)?);
            (from < to).then_some(GeoValue::Curve { from, to })?
        }
        (ObjectKind::Angle, _) => {
            GeoValue::Angle(AngleValue { radians: radians(env.state(), eval(expr)?), arc: None })
        }
        _ => GeoValue::Number(eval(expr)?),
    })
}
