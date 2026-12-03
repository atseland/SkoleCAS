//! Funksjonsdrøfting: nullpunkter, ekstremalpunkter, vendepunkter og tangenter.

use skolecas_expr::Expr;

use crate::calculus;
use crate::convert;
use crate::error::{CasError, Result, invalid, unsupported};
use crate::node::{self, Node};
use crate::numeric::{self, Fun};
use crate::simplify::{self, simplify};
use crate::solve::{self, Domain, Root};

/// Nullpunktene til `f` som løsninger, i stigende rekkefølge.
fn zeros_of(f: &Node, var: &str, range: Option<(f64, f64)>) -> Result<Vec<Root>> {
    let list = match range {
        Some((a, b)) => {
            let fun = Fun::new(f, var)?;
            numeric::roots_in(&|x| fun.at(x), a, b)
                .into_iter()
                .filter_map(Root::approximate)
                .collect()
        }
        None => {
            let roots = solve::equation(&convert::to_expr(f)?, var, Domain::Real)?;
            if roots.all {
                return invalid("Uttrykket er null for alle verdier.");
            }
            roots.list
        }
    };
    if list.iter().any(|r| r.param.is_some()) {
        return unsupported("Det finnes uendelig mange punkter. Oppgi et intervall.");
    }
    Ok(list)
}

/// Skifter `g` fortegn i punktet `at`? `others` er de øvrige nullpunktene.
fn changes_sign(g: &Node, var: &str, at: f64, others: &[f64]) -> Result<bool> {
    let fun = Fun::new(g, var)?;
    let gap =
        others.iter().map(|o| (o - at).abs()).filter(|d| *d > 1e-9).fold(f64::INFINITY, f64::min);
    let h = (gap / 3.0).min(1e-3 * at.abs().max(1.0));
    let (a, b) = (fun.at(at - h), fun.at(at + h));
    Ok(a.is_finite() && b.is_finite() && a * b < 0.0)
}

fn point(f: &Node, var: &str, root: &Root) -> Result<Option<Expr>> {
    let y = f.subs(var, &root.value);
    if y == Node::Undefined {
        return Ok(None);
    }
    let y = simplify(&y)?;
    if !y.has_symbols() && numeric::value(&y).is_none() {
        return Ok(None);
    }
    let x = root.to_expr()?;
    let y = convert::to_expr(&y)?;
    let y = if root.exact { y } else { numeric::approximate(&y, 12)? };
    Ok(Some(Expr::Tuple(vec![x, y])))
}

/// Punkter der den deriverte av orden `order - 1` har ekstremalverdi, altså der den deriverte av
/// orden `order` skifter fortegn.
fn turning(f: &Node, var: &str, order: u32, range: Option<(f64, f64)>) -> Result<Vec<Expr>> {
    let f = simplify(f)?;
    let d = calculus::derivative(&f, var, order)?;
    if d.is_zero() {
        return Ok(Vec::new());
    }
    let roots = zeros_of(&d, var, range)?;
    let values: Vec<f64> = roots.iter().filter_map(|r| numeric::value(&r.value)).collect();
    let mut out = Vec::new();
    for r in &roots {
        let Some(at) = numeric::value(&r.value) else { continue };
        if changes_sign(&d, var, at, &values)? {
            out.extend(point(&f, var, r)?);
        }
    }
    Ok(out)
}

pub(crate) fn roots(f: &Node, var: &str, range: Option<(f64, f64)>) -> Result<Vec<Root>> {
    zeros_of(f, var, range)
}

pub(crate) fn extrema(f: &Node, var: &str, range: Option<(f64, f64)>) -> Result<Vec<Expr>> {
    turning(f, var, 1, range)
}

pub(crate) fn inflections(f: &Node, var: &str, range: Option<(f64, f64)>) -> Result<Vec<Expr>> {
    turning(f, var, 2, range)
}

/// Tangenten til grafen i `x = a`, som likningen `y = …`.
pub(crate) fn tangent(f: &Node, var: &str, a: &Node) -> Result<Expr> {
    let f = simplify(f)?;
    let value = f.subs(var, a);
    let slope = calculus::derivative(&f, var, 1)?.subs(var, a);
    if value == Node::Undefined || slope == Node::Undefined {
        return Err(CasError::Undefined);
    }
    let line = node::add(vec![
        node::mul(vec![slope.clone(), node::sym(var)]),
        value,
        node::neg(node::mul(vec![slope, a.clone()])),
    ]);
    let line = simplify(&simplify::expand(&line)?)?;
    Ok(Expr::equation(Expr::symbol("y"), convert::to_expr(&line)?))
}
