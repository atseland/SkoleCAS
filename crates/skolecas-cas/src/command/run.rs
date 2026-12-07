//! Utførelsen av kommandoene, én funksjon per kommando.

use super::*;
use crate::PointKind;

type Wrong<'a> = &'a dyn Fn() -> CasError;

pub(super) fn run(command: Command, args: &[Expr], mode: Mode, wrong: Wrong) -> Result<Expr> {
    let first = args.first().ok_or_else(wrong)?;
    let rest = &args[1..];
    match command {
        Command::Simplify => {
            alone(rest, wrong)?;
            crate::simplify(first)
        }
        Command::Expand => {
            alone(rest, wrong)?;
            crate::expand(first)
        }
        Command::Factor => {
            alone(rest, wrong)?;
            crate::factor(first)
        }
        Command::Solve | Command::ComplexSolve => solve(command, first, rest, wrong),
        Command::NumericSolve => numeric_solve(first, rest, wrong),
        Command::Derivative => derivative(first, rest, wrong),
        Command::Integral => integral(first, rest, wrong),
        Command::Substitute => substitute(first, rest, wrong),
        Command::Roots
        | Command::Extremum
        | Command::LocalMaximum
        | Command::LocalMinimum
        | Command::StationaryInflection
        | Command::Inflection => points(command, first, rest, wrong),
        Command::Tangent => tangent(first, rest, wrong),
        Command::Limit => limit(first, rest, wrong),
        Command::Numeric => decimals(first, rest, mode, wrong),
        Command::PartialFractions => partial_fractions(first, rest, wrong),
        Command::Sum => {
            let [index, from, to] = rest else { return Err(wrong()) };
            crate::sum(first, index, from, to)
        }
        Command::Product => {
            let [index, from, to] = rest else { return Err(wrong()) };
            crate::product(first, index, from, to)
        }
        Command::Factorial => {
            alone(rest, wrong)?;
            crate::simplify(&Expr::unary(skolecas_expr::UnaryOp::Factorial, first.clone()))
        }
        Command::Matrix(operation) => {
            alone(rest, wrong)?;
            matrix::operation(operation, first)
        }
        Command::Identity => {
            alone(rest, wrong)?;
            matrix::identity_expr(first)
        }
        Command::Taylor => taylor(first, rest, wrong),
        Command::Ode => crate::solve_ode(args),
        Command::School(helper) => {
            if args.len() != helper.arity() {
                return Err(wrong());
            }
            school::run(helper, args)
        }
    }
}

/// Er `e` bare ulikheter mellom `var` og tall (alene, i liste eller bundet med «og»)? `Some(true)`
/// når minst én grense er forskjellig fra null.
fn bounds_on(e: &Expr, var: &str) -> Option<bool> {
    match e {
        Expr::List(items) => items.iter().try_fold(false, |acc, i| Some(acc | bounds_on(i, var)?)),
        Expr::Binary { op: BinaryOp::And, lhs, rhs } => {
            Some(bounds_on(lhs, var)? | bounds_on(rhs, var)?)
        }
        Expr::Relation { op, lhs, rhs } if *op != skolecas_expr::RelOp::Ne => {
            let other = match (&**lhs, &**rhs) {
                (Expr::Symbol(s), o) | (o, Expr::Symbol(s)) if s == var => o,
                _ => return None,
            };
            if !other.free_symbols().is_empty() {
                return None;
            }
            Some(!crate::convert::from_expr(other).is_ok_and(|n| n.is_zero()))
        }
        _ => None,
    }
}

/// Kommandoen tar bare ett argument.
fn alone(rest: &[Expr], wrong: Wrong) -> Result<()> {
    if rest.is_empty() { Ok(()) } else { Err(wrong()) }
}

/// `Løs(likning)`, `Løs(likning, variabel)` og eventuelle antakelser eller et intervall etter det.
fn solve(command: Command, first: &Expr, rest: &[Expr], wrong: Wrong) -> Result<Expr> {
    let (vars, extra) = match rest.split_first() {
        Some((v, extra)) => match variables(v) {
            Some(vars) => (vars, extra),
            None => (Vec::new(), rest),
        },
        None => (Vec::new(), rest),
    };
    if matrix::involves(first) {
        if command != Command::Solve || !extra.is_empty() {
            return Err(wrong());
        }
        return Ok(solutions(matrix::solve(first, &vars)?));
    }
    if let Some((low, high, closed)) = range(extra) {
        if command != Command::Solve {
            return Err(wrong());
        }
        let var = match vars.as_slice() {
            [v] => v.clone(),
            [] => crate::solve::default_variable(&first.free_symbols())?,
            _ => return Err(wrong()),
        };
        let equation = implicit_products(first, &var);
        return Ok(solutions(interval::solve(&equation, &var, low, high, closed)?));
    }
    // Grenser på den ukjente (`0 < x < π`) er en del av oppgaven, ikke en antakelse om fortegn.
    if let [v] = vars.as_slice()
        && !extra.is_empty()
        && extra.iter().all(|e| bounds_on(e, v).is_some())
        && extra.iter().any(|e| bounds_on(e, v) == Some(true))
    {
        let mut items = vec![implicit_products(first, v)];
        items.extend(extra.iter().cloned());
        let domain = if command == Command::Solve { Domain::Real } else { Domain::Complex };
        let all = Assumptions::new();
        return Ok(solutions(crate::solve_assuming(&Expr::List(items), &vars, domain, &all)?));
    }
    let mut assumptions = Assumptions::new();
    for e in extra {
        if !is_assumption(e) {
            return Err(wrong());
        }
        assumptions.add_expr(e)?;
    }
    let domain = if command == Command::Solve { Domain::Real } else { Domain::Complex };
    let equation = match vars.as_slice() {
        [v] => implicit_products(first, v),
        _ => first.clone(),
    };
    let mut list = crate::solve_assuming(&equation, &vars, domain, &assumptions)?;
    angle::mark_periodic(&mut list, &equation, &vars);
    Ok(solutions(list))
}

fn numeric_solve(first: &Expr, rest: &[Expr], wrong: Wrong) -> Result<Expr> {
    let list = match rest {
        [] => crate::nsolve(first, &[])?,
        [Expr::Equation { lhs, rhs }] => {
            crate::nsolve_near(first, symbol(lhs).ok_or_else(wrong)?, real(rhs)?)?
        }
        [Expr::Assign { name, params: None, value }] => {
            crate::nsolve_near(first, name, real(value)?)?
        }
        [v] => crate::nsolve(first, &variables(v).ok_or_else(wrong)?)?,
        [a, b] => {
            let (f, hint) = function(first).unwrap_or_else(|_| (first.clone(), None));
            let var = variable_of(&f, hint)?;
            crate::nsolve_interval(first, &var, real(a)?, real(b)?)?
        }
        [v, a, b] => {
            crate::nsolve_interval(first, symbol(v).ok_or_else(wrong)?, real(a)?, real(b)?)?
        }
        _ => return Err(wrong()),
    };
    Ok(solutions(list))
}

fn derivative(first: &Expr, rest: &[Expr], wrong: Wrong) -> Result<Expr> {
    let (f, hint) = function(first)?;
    let (var, order) = match rest {
        [] => (variable_of(&f, hint)?, 1),
        [a] => match symbol(a) {
            Some(v) => (v.to_owned(), 1),
            None => (variable_of(&f, hint)?, derivative_order(a, wrong)?),
        },
        [v, k] => (symbol(v).ok_or_else(wrong)?.to_owned(), derivative_order(k, wrong)?),
        _ => return Err(wrong()),
    };
    crate::derivative(&f, &var, order)
}

fn integral(first: &Expr, rest: &[Expr], wrong: Wrong) -> Result<Expr> {
    let (f, hint) = function(first)?;
    match rest {
        [] => crate::integrate(&f, &variable_of(&f, hint)?),
        [v] => crate::integrate(&f, symbol(v).ok_or_else(wrong)?),
        [a, b] => crate::integrate_definite(&f, &variable_of(&f, hint)?, a, b),
        [v, a, b] => crate::integrate_definite(&f, symbol(v).ok_or_else(wrong)?, a, b),
        _ => Err(wrong()),
    }
}

fn substitute(first: &Expr, rest: &[Expr], wrong: Wrong) -> Result<Expr> {
    let pairs: Vec<(String, Expr)> = match rest {
        [v, value] => vec![(symbol(v).ok_or_else(wrong)?.to_owned(), value.clone())],
        [assignments] => {
            let items = match assignments {
                Expr::List(v) => v.clone(),
                other => vec![other.clone()],
            };
            items
                .iter()
                .map(|e| match e {
                    Expr::Equation { lhs, rhs } => Some((symbol(lhs)?.to_owned(), (**rhs).clone())),
                    Expr::Assign { name, params: None, value } => {
                        Some((name.clone(), (**value).clone()))
                    }
                    _ => None,
                })
                .collect::<Option<_>>()
                .ok_or_else(wrong)?
        }
        _ => return Err(wrong()),
    };
    crate::substitute_all(first, &pairs)
}

/// Nullpunkter, topp-, bunn-, terrasse- og vendepunkter.
fn points(command: Command, first: &Expr, rest: &[Expr], wrong: Wrong) -> Result<Expr> {
    let (f, hint) = function(first)?;
    let (var, range, ends) = match rest {
        [] => (variable_of(&f, hint)?, None, None),
        [v] => (symbol(v).ok_or_else(wrong)?.to_owned(), None, None),
        [a, b] => (variable_of(&f, hint)?, Some((real(a)?, real(b)?)), Some((a, b))),
        _ => return Err(wrong()),
    };
    if range.is_some_and(|(a, b)| !(a < b && a.is_finite() && b.is_finite())) {
        return invalid(msg!("cas.invalidInterval"));
    }
    let kinds: &[PointKind] = match command {
        Command::Roots => return Ok(Expr::List(crate::roots(&f, &var, range)?)),
        Command::Inflection => return Ok(Expr::List(crate::inflection_points(&f, &var, range)?)),
        Command::LocalMaximum => &[PointKind::Maximum],
        Command::LocalMinimum => &[PointKind::Minimum],
        Command::StationaryInflection => &[PointKind::Terrace],
        _ => &[PointKind::Maximum, PointKind::Minimum, PointKind::Terrace],
    };
    let found = crate::stationary_points(&f, &var, range, ends, kinds)?;
    // `Ekstremalpunkt` gir flere typer i samme liste; da står typen foran hvert punkt.
    let labelled = kinds.len() > 1;
    Ok(Expr::List(
        found
            .into_iter()
            .map(|(kind, point)| match labelled {
                true => Expr::equation(Expr::symbol(label(kind)), point),
                false => point,
            })
            .collect(),
    ))
}

/// Navnet på typen, det samme som kommandoen som finner den.
fn label(kind: PointKind) -> &'static str {
    commands::norwegian(Op::Cas(match kind {
        PointKind::Maximum => CasOp::LocalMaximum,
        PointKind::Minimum => CasOp::LocalMinimum,
        PointKind::Terrace => CasOp::StationaryInflection,
    }))
}

fn tangent(first: &Expr, rest: &[Expr], wrong: Wrong) -> Result<Expr> {
    let [second] = rest else { return Err(wrong()) };
    // Både Tangent(a, f), Tangent(punkt, f) og Tangent(f, a) godtas.
    let is_position = |e: &Expr| matches!(e, Expr::Tuple(_)) || e.free_symbols().is_empty();
    let (at, f) =
        if is_position(first) && !is_position(second) { (first, second) } else { (second, first) };
    let at = match at {
        Expr::Tuple(p) => p.first().ok_or_else(wrong)?,
        Expr::Equation { rhs, .. } => rhs,
        other => other,
    };
    let (f, hint) = function(f)?;
    crate::tangent(&f, &variable_of(&f, hint)?, at)
}

fn limit(first: &Expr, rest: &[Expr], wrong: Wrong) -> Result<Expr> {
    let (f, hint) = function(first)?;
    match rest {
        [a] => crate::limit(&f, &variable_of(&f, hint)?, a),
        [v, a] => crate::limit(&f, symbol(v).ok_or_else(wrong)?, a),
        _ => Err(wrong()),
    }
}

fn decimals(first: &Expr, rest: &[Expr], mode: Mode, wrong: Wrong) -> Result<Expr> {
    let digits = match (rest, mode) {
        ([], Mode::Numeric { digits }) => digits,
        ([], Mode::Exact) => 10,
        ([d], _) => whole(d, 15.0).filter(|d| *d > 0).ok_or_else(wrong)? as u8,
        _ => return Err(wrong()),
    };
    crate::numeric(first, digits)
}

fn partial_fractions(first: &Expr, rest: &[Expr], wrong: Wrong) -> Result<Expr> {
    let (f, hint) = function(first)?;
    let var = match rest {
        [] => hint,
        [v] => Some(symbol(v).ok_or_else(wrong)?.to_owned()),
        _ => return Err(wrong()),
    };
    crate::partial_fractions(&f, var.as_deref())
}

fn taylor(first: &Expr, rest: &[Expr], wrong: Wrong) -> Result<Expr> {
    let (f, hint) = function(first)?;
    let (var, a, order) = match rest {
        [a, order] => (variable_of(&f, hint)?, a, order),
        [v, a, order] => (symbol(v).ok_or_else(wrong)?.to_owned(), a, order),
        _ => return Err(wrong()),
    };
    let order = whole(order, 1e6).ok_or_else(wrong)?;
    crate::taylor::polynomial(&f, &var, a, order)
}
