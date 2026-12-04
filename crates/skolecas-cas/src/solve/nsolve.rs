//! Numeriske løsninger (søkene ligger i `skolecas-num`).

use super::*;

pub(super) fn numeric_solution(var: &str, v: f64) -> Result<Solution> {
    Ok(Solution::Values {
        values: vec![(var.to_owned(), numeric::decimal_expr(v, DIGITS)?)],
        exact: false,
        conditions: Vec::new(),
    })
}

pub(super) fn function_of(expr: &Expr, var: &str) -> Result<Fun> {
    Fun::new(&convert::difference(expr)?, var)
}

/// Området det numeriske søket uten intervall dekker.
pub(crate) const SEARCHED: (f64, f64) = (-1e6, 1e6);

/// Et søk uten treff er ikke et bevis, og vises derfor ikke som en tom løsningsmengde.
pub(crate) fn nothing_found(a: f64, b: f64) -> CasError {
    CasError::Unsupported(msg!("cas.noSolutionInInterval", a = a, b = b))
}

/// Finner heller ikke det numeriske søket på hele tallinja noe nullpunkt?
pub(crate) fn search_is_empty(expr: &Expr, var: &str) -> bool {
    if expr.free_symbols().iter().any(|s| s != var) {
        return false;
    }
    let Ok(fun) = function_of(expr, var) else { return false };
    !crate::budget::exhausted() && numeric::roots_global(&|x| fun.at(x)).is_empty()
}

/// Viser de symbolske metodene at det ikke finnes løsninger i `[a, b]`?
pub(crate) fn proves_no_roots(expr: &Expr, var: &str, (a, b): (f64, f64)) -> bool {
    let Ok(p) = Prepared::new(expr, var, Domain::Real) else { return false };
    if p.f.symbols().iter().any(|s| s != var) || p.is_identity(var) {
        return false;
    }
    let Ok(roots) = zeros(&double_angles(&prepare(&p.f, var)), var, Domain::Real, 0) else {
        return false;
    };
    let margin = 1e-6 * a.abs().max(b.abs()).max(1.0);
    !roots.all
        && roots.list.iter().all(|r| {
            r.param.is_none()
                && (is_unreal(&r.value)
                    || numeric::value(&r.value).is_some_and(|v| v < a - margin || v > b + margin))
        })
}

/// Numeriske løsninger av én likning i `[a, b]`, eller på hele tallinja.
pub(crate) fn numeric_roots(
    expr: &Expr,
    var: &str,
    range: Option<(f64, f64)>,
) -> Result<Vec<Solution>> {
    let fun = function_of(expr, var)?;
    let f = |x: f64| fun.at(x);
    let mut conditions = Vec::new();
    constraint::as_written(expr, var, &mut conditions);
    let found = match range {
        Some((a, b)) if a.is_finite() && b.is_finite() && a < b => {
            let difference = convert::difference(expr)?;
            if let Some((from, to)) = zero_stretch(&difference, var, &conditions, (a, b)) {
                return unsupported(msg!("cas.holdsOnInterval", from = from, to = to));
            }
            let mut found = numeric::all_roots_in(&f, a, b)?;
            add_factor_roots(&mut found, &difference, &f, &conditions, var, (a, b))?;
            add_edge_roots(&mut found, &f, &conditions, var, (a, b));
            found.retain(|x| !in_hole(&conditions, var, *x));
            if found.is_empty() && !proves_no_roots(expr, var, (a, b)) {
                return Err(nothing_found(a, b));
            }
            found
        }
        Some(_) => return invalid(msg!("cas.invalidInterval")),
        None => {
            let (mut found, endless) = global_roots(&f, &conditions, var);
            add_edge_roots(&mut found, &f, &conditions, var, (f64::NEG_INFINITY, f64::INFINITY));
            found.retain(|x| !in_hole(&conditions, var, *x));
            if endless {
                return unsupported(msg!("cas.verySolutions"));
            }
            if found.is_empty() {
                let (a, b) = SEARCHED;
                return unsupported(msg!("cas.noSolutionTryInterval", a = a, b = b));
            }
            found
        }
    };
    found.into_iter().map(|v| numeric_solution(var, v)).collect()
}

/// Newtons metode fra en startverdi.
pub(crate) fn numeric_near(expr: &Expr, var: &str, start: f64) -> Result<Vec<Solution>> {
    let fun = function_of(expr, var)?;
    let f = |x: f64| fun.at(x);
    let mut conditions = Vec::new();
    constraint::as_written(expr, var, &mut conditions);
    let real = |x: &f64| !in_hole(&conditions, var, *x);
    let found = numeric::newton(&f, start).filter(real).or_else(|| {
        numeric::roots_global(&f)
            .into_iter()
            .filter(real)
            .min_by(|a, b| (a - start).abs().total_cmp(&(b - start).abs()))
    });
    if found.is_none() {
        let (a, b) = SEARCHED;
        return Err(nothing_found(a, b));
    }
    found.into_iter().map(|v| numeric_solution(var, v)).collect()
}

/// Newtons metode for et kvadratisk system fra flere startpunkter.
pub(crate) fn numeric_system(equations: &[Expr], vars: &[String]) -> Result<Vec<Solution>> {
    use skolecas_expr::Env;
    let vars = if vars.is_empty() { system_variables(equations) } else { vars.to_vec() };
    let n = vars.len();
    if n != equations.len() || n > 3 {
        return unsupported(msg!("cas.numericSystem"));
    }
    let functions = equations
        .iter()
        .map(|e| convert::to_expr(&convert::difference(e)?))
        .collect::<Result<Vec<_>>>()?;
    struct Point<'a>(&'a [String], &'a [f64]);
    impl Env for Point<'_> {
        fn var(&self, name: &str) -> Option<f64> {
            self.0.iter().position(|v| v == name).map(|i| self.1[i])
        }
    }
    let eval = |p: &[f64]| -> Result<Vec<f64>> {
        functions.iter().map(|f| Ok(eval_f64(f, &Point(&vars, p))?)).collect()
    };
    let found = skolecas_num::search::newton_system(n, eval)?;
    if found.is_empty() {
        return unsupported(msg!("cas.numericNoSolution"));
    }
    found
        .into_iter()
        .map(|p| {
            let values = vars
                .iter()
                .zip(p)
                .map(|(v, x)| {
                    let x = if x.abs() < 1e-11 { 0.0 } else { x };
                    Ok((v.clone(), numeric::decimal_expr(x, DIGITS)?))
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(Solution::Values { values, exact: false, conditions: Vec::new() })
        })
        .collect()
}
