//! Søket etter nullpunkter, ekstremalpunkter og skjæringer uten valgt intervall: det gjelder
//! hele tallinja. Polynomer løses direkte, og ellers spørres den symbolske motoren. Gir ingen av
//! dem alle løsningene (uendelig mange, uløst), søker kalleren numerisk i [`DEFAULT_RANGE`], og
//! svaret regnes som avgrenset.

use skolecas_expr::commands::{self, CasOp, Op};
use skolecas_expr::{BinaryOp, EmptyEnv, Env, Expr, UnaryOp, eval_f64};

use crate::Definition;
use crate::conic::isolate_roots;
use crate::construction::State;
use crate::polynomial::univariate;
use crate::symbolic::{self, StateLookup};
use crate::{angles, memo};

/// Intervallet det søkes numerisk i når hele tallinja ikke kan dekkes.
pub(crate) const DEFAULT_RANGE: (f64, f64) = (-20.0, 20.0);

/// Intervallet til et søk uten valgte grenser.
pub const WHOLE_LINE: (f64, f64) = (f64::NEG_INFINITY, f64::INFINITY);

pub(crate) fn is_whole(from: f64, to: f64) -> bool {
    (from, to) == WHOLE_LINE
}

/// Hvor nær null (relativt) et vendepunkt i et polynom må være for å være en dobbel rot.
const TOUCH: f64 = 1e-13;

/// Kan søk på `expr` gjøres uten den symbolske motoren?
pub(crate) fn is_polynomial(expr: &Expr, var: &str, env: &dyn Env) -> bool {
    univariate(expr, var, env).is_some()
}

/// Nullpunktene til et polynom. Faktorene i et produkt eller en potens løses hver for seg, som er
/// nøyaktigere enn å gange ut først.
fn polynomial_roots(expr: &Expr, var: &str, env: &dyn Env) -> Option<Vec<f64>> {
    let whole = univariate(expr, var, env)?.coefficients()?;
    // Nullpolynomet har ingen enkeltstående nullpunkter.
    if whole.is_empty() {
        return Some(Vec::new());
    }
    let factors = match expr {
        Expr::Binary { op: BinaryOp::Mul, lhs, rhs } => Some(vec![&**lhs, &**rhs]),
        Expr::Binary { op: BinaryOp::Pow, lhs, .. } if whole.len() > 1 => Some(vec![&**lhs]),
        Expr::Binary { op: BinaryOp::Div, lhs, .. } => Some(vec![&**lhs]),
        Expr::Unary { op: UnaryOp::Neg, expr } => Some(vec![&**expr]),
        _ => None,
    };
    let mut roots = match factors {
        Some(factors) => {
            let mut roots = Vec::new();
            for factor in factors {
                roots.extend(polynomial_roots(factor, var, env)?);
            }
            roots
        }
        None => isolate_roots(&whole, TOUCH).into_iter().map(round).collect(),
    };
    Some(tidy(&mut roots))
}

/// Runder bort støyen i siste siffer (`19.999999999999996`).
fn round(x: f64) -> f64 {
    let rounded = (x * 1e9).round() / 1e9;
    if (rounded - x).abs() <= 1e-13 * x.abs().max(1.0) { rounded + 0.0 } else { x }
}

/// Stigende, uten gjentakelser.
fn tidy(roots: &mut Vec<f64>) -> Vec<f64> {
    roots.retain(|x| x.is_finite());
    roots.sort_by(f64::total_cmp);
    roots.dedup_by(|next, kept| (*next - *kept).abs() <= 1e-9 * kept.abs().max(1.0));
    std::mem::take(roots)
}

/// Hva den symbolske motoren svarer på `command(body, var)`, husket til noe svaret bygger på endres.
fn ask(state: &State, command: &str, body: &Expr, var: &str) -> Option<Expr> {
    let ask = Expr::call(command, vec![body.clone(), Expr::symbol(var)]);
    let lookup = StateLookup(state);
    let key = memo::key(&ask, &lookup, state.degrees);
    let answer = memo::get(&key).or_else(|| {
        let start = std::time::Instant::now();
        let answer = symbolic::derive(state, &Definition::Expression(ask))?;
        memo::put(key, &answer, start.elapsed());
        Some(answer)
    })?;
    answer.ok()
}

fn value(state: &State, expr: &Expr) -> Option<f64> {
    // Svar i gradmodus står slik de leses der.
    let value = if state.degrees {
        eval_f64(&angles::radian_form(expr), &EmptyEnv)
    } else {
        eval_f64(expr, &EmptyEnv)
    };
    value.ok().filter(|v| v.is_finite())
}

/// Alle nullpunktene til `body` på tallinja, eller `None` når ingen av metodene kan stå for det.
pub(crate) fn zeros(state: &State, body: &Expr, var: &str, env: &dyn Env) -> Option<Vec<f64>> {
    if let Some(roots) = polynomial_roots(body, var, env) {
        return Some(roots);
    }
    let Expr::List(items) = ask(state, commands::norwegian(Op::Cas(CasOp::Roots)), body, var)?
    else {
        return None;
    };
    let mut roots = items
        .iter()
        .map(|item| match item {
            Expr::Equation { rhs, .. } => value(state, rhs),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(tidy(&mut roots))
}

/// Alle `x` der `body` har topp- eller bunnpunkt, eller `None` som i [`zeros`].
pub(crate) fn turning_points(
    state: &State,
    body: &Expr,
    var: &str,
    env: &dyn Env,
) -> Option<Vec<f64>> {
    if let Some(c) = univariate(body, var, env).and_then(|p| p.coefficients()) {
        let derivative: Vec<f64> =
            c.iter().enumerate().skip(1).map(|(i, v)| v * i as f64).collect();
        let flat = isolate_roots(&derivative, TOUCH);
        let slope = |x: f64| derivative.iter().rev().fold(0.0, |acc, v| acc * x + v);
        // Fortegnet mellom nabonullpunktene avgjør om den deriverte skifter fortegn.
        let beside = |i: usize, side: isize| {
            let at = flat[i];
            match i.checked_add_signed(side).and_then(|j| flat.get(j)) {
                Some(other) => slope(0.5 * (at + other)),
                None => slope(at + side as f64 * at.abs().max(1.0)),
            }
        };
        let mut found: Vec<f64> = (0..flat.len())
            .filter(|&i| beside(i, -1) * beside(i, 1) < 0.0)
            .map(|i| round(flat[i]))
            .collect();
        return Some(tidy(&mut found));
    }
    let Expr::List(items) = ask(state, commands::norwegian(Op::Cas(CasOp::Extremum)), body, var)?
    else {
        return None;
    };
    // Svaret merker hvert punkt med typen; et terrassepunkt er ikke et topp- eller bunnpunkt.
    let terrace = commands::norwegian(Op::Cas(CasOp::StationaryInflection));
    let mut found = items
        .iter()
        .filter(
            |item| !matches!(item, Expr::Equation { lhs, .. } if **lhs == Expr::symbol(terrace)),
        )
        .map(|item| match item {
            Expr::Equation { rhs, .. } => match &**rhs {
                Expr::Tuple(point) => value(state, point.first()?),
                _ => None,
            },
            Expr::Tuple(point) => value(state, point.first()?),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(tidy(&mut found))
}
