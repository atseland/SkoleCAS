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
    let (stripped, conditions) = lift_conditions(first);
    if !conditions.is_empty() {
        // `Når(verdi, betingelse)` fra en rekke: verdien står i likningen, betingelsen følger med
        // som en del av oppgaven, så løsninger der rekken divergerer forkastes.
        let combined = match stripped {
            Expr::List(mut items) => {
                items.extend(conditions);
                Expr::List(items)
            }
            other => {
                conditions.into_iter().fold(other, |all, c| Expr::binary(BinaryOp::And, all, c))
            }
        };
        // Et intervall blir to grenser, siden intervallsøket bare tar ulikheter.
        let (vars, after) = match rest.split_first() {
            Some((v, after)) => match variables(v) {
                Some(vars) => (vars, after),
                None => (Vec::new(), rest),
            },
            None => (Vec::new(), rest),
        };
        if let Some((low, high, (low_closed, high_closed))) = range(after) {
            let var = match vars.as_slice() {
                [v] => v.clone(),
                [] => crate::solve::default_variable(&combined.free_symbols())?,
                _ => return Err(wrong()),
            };
            let x = Expr::symbol(var.clone());
            let lower =
                if low_closed { skolecas_expr::RelOp::Ge } else { skolecas_expr::RelOp::Gt };
            let upper =
                if high_closed { skolecas_expr::RelOp::Le } else { skolecas_expr::RelOp::Lt };
            let bounds = [
                Expr::symbol(var),
                Expr::relation(lower, x.clone(), low.clone()),
                Expr::relation(upper, x, high.clone()),
            ];
            return solve(command, &combined, &bounds, wrong);
        }
        return solve(command, &combined, rest, wrong);
    }
    // `Løs(f(x) = 16)` med `f` definert på en mengde: likningen kommer med mengdens ulikheter,
    // som om de var skrevet etter variabelen.
    let (first, restriction) = match first {
        Expr::Assign { name, params: Some(_), pieces } if name.is_empty() => {
            match pieces.as_slice() {
                [Piece { value, condition: Some(domain) }] => (value, Some((first, domain))),
                _ => (first, None),
            }
        }
        other => (other, None),
    };
    let extended =
        restriction.and_then(|(wrapper, domain)| restricted_solve(wrapper, rest, domain));
    let rest = extended.as_deref().unwrap_or(rest);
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
    let inferred = match vars.as_slice() {
        [] => crate::solve::default_variable(&first.free_symbols()).ok(),
        [v] => Some(v.clone()),
        _ => None,
    };
    let bounded =
        inferred.filter(|v| !extra.is_empty() && extra.iter().all(|e| bounds_on(e, v).is_some()));
    let bounded = bounded.as_ref();
    let with_bounds = |v: &String| -> Result<Expr> {
        let mut items = vec![implicit_products(first, v)];
        items.extend(extra.iter().cloned());
        let domain = if command == Command::Solve { Domain::Real } else { Domain::Complex };
        let all = Assumptions::new();
        let question = Expr::List(items);
        let mut list = crate::solve_assuming(&question, &vars, domain, &all)?;
        angle::mark_periodic(&mut list, &question, &vars);
        Ok(solutions(list))
    };
    if let Some(v) = bounded
        && extra.iter().any(|e| bounds_on(e, v) == Some(true))
    {
        return with_bounds(v);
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
    let mut list = match crate::solve_assuming(&equation, &vars, domain, &assumptions) {
        Ok(list) => list,
        // `x >= 0` på en periodisk løsning er en grense på `k`, ikke en antakelse om fortegn.
        Err(CasError::Unsupported(m)) if m.code == msg!("cas.assumptionInfinite").code => {
            return match bounded {
                Some(v) => with_bounds(v),
                None => Err(CasError::Unsupported(m)),
            };
        }
        Err(e) => return Err(e),
    };
    angle::mark_periodic(&mut list, &equation, &vars);
    Ok(solutions(list))
}

/// `e` uten `Når(verdi, ulikheter…)`-merker (verdien blir stående), og ulikhetene fra dem.
/// Merker med andre betingelser enn ulikheter (heltallsparametre, grader) står urørt.
fn lift_conditions(e: &Expr) -> (Expr, Vec<Expr>) {
    let mut found = Vec::new();
    let out = lift(e, &mut found);
    (out, found)
}

fn lift(e: &Expr, found: &mut Vec<Expr>) -> Expr {
    if let Expr::Call { name, args } = e
        && name == crate::condition::WHEN
        && let Some((value, conds)) = args.split_first()
        && !conds.is_empty()
        && conds.iter().all(|c| matches!(c, Expr::Relation { .. }))
    {
        found.extend(conds.iter().cloned());
        return lift(value, found);
    }
    e.map_children(|c| lift(c, found))
}

/// Argumentene til `Løs` med ulikhetene i definisjonsmengden `domain` lagt til etter variabelen.
/// `None` når brukeren selv ga et intervall, eller mengden ikke bare er grenser på variabelen.
fn restricted_solve(wrapper: &Expr, rest: &[Expr], domain: &Expr) -> Option<Vec<Expr>> {
    let Expr::Assign { params: Some(params), pieces, .. } = wrapper else { return None };
    let [Piece { value, .. }] = pieces.as_slice() else { return None };
    let (var, extra) = match rest.split_first() {
        Some((v, extra)) if variables(v).is_some() => (variables(v)?, extra),
        _ => (vec![params.first()?.clone()], rest),
    };
    let [var] = var.as_slice() else { return None };
    if !extra.is_empty() || value.free_symbols().is_empty() {
        return None;
    }
    let mut leaves = Vec::new();
    super::leaves(domain, BinaryOp::And, &mut leaves);
    leaves.iter().all(|l| bounds_on(l, var).is_some()).then(|| {
        let mut out = vec![Expr::symbol(var.clone())];
        out.extend(leaves.into_iter().cloned());
        out
    })
}

fn numeric_solve(first: &Expr, rest: &[Expr], wrong: Wrong) -> Result<Expr> {
    let list = match rest {
        [] => crate::nsolve(first, &[])?,
        [Expr::Equation { lhs, rhs }] => {
            crate::nsolve_near(first, symbol(lhs).ok_or_else(wrong)?, real(rhs)?)?
        }
        [assigned @ Expr::Assign { name, params: None, .. }] => {
            crate::nsolve_near(first, name, real(assigned.assigned_value().unwrap_or(assigned))?)?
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

/// Analysens fundamentalteorem: `d/dx ∫ f(t) dt` fra `a(x)` til `b(x)` er `f(b)·b' − f(a)·a'`.
/// Integranden trenger ikke ha en elementær antiderivert. `None` når argumentene ikke har den
/// formen, og da regnes uttrykket som vanlig.
pub(super) fn fundamental_theorem(args: &[Expr]) -> Option<Result<Expr>> {
    let Expr::Call { name, args: inner } = args.first()? else { return None };
    if command_op(name) != Some(CasOp::Integral) {
        return None;
    }
    let [body, Expr::Symbol(t), a, b] = inner.as_slice() else { return None };
    let var = match &args[1..] {
        [] => {
            let mut free = b.free_symbols();
            free.extend(a.free_symbols());
            crate::solve::default_variable(&free).ok()?
        }
        [Expr::Symbol(v)] => v.clone(),
        _ => return None,
    };
    let moves = |e: &Expr| e.free_symbols().contains(&var);
    if *t == var || (!moves(a) && !moves(b)) || body.free_symbols().contains(&var) {
        return None;
    }
    let term = |bound: &Expr| -> Result<Option<Expr>> {
        if !moves(bound) {
            return Ok(None);
        }
        let value = crate::substitute(body, t, bound)?;
        let slope = crate::derivative(bound, &var, 1)?;
        Ok(Some(Expr::binary(BinaryOp::Mul, value, slope)))
    };
    let result = (|| {
        let upper = term(b)?;
        let lower = term(a)?;
        let sum = match (upper, lower) {
            (Some(u), Some(l)) => Expr::binary(BinaryOp::Sub, u, l),
            (Some(u), None) => u,
            (None, Some(l)) => Expr::unary(skolecas_expr::UnaryOp::Neg, l),
            (None, None) => return Err(CasError::CannotIntegrate),
        };
        crate::simplify(&sum)
    })();
    Some(result)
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
                    Expr::Assign { name, params: None, pieces } => {
                        Some((name.clone(), pieces[0].value.clone()))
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
    let f = keep_domain(first, f);
    let var = match rest {
        [] => variable_of(&f, hint)?,
        [v] => symbol(v).ok_or_else(wrong)?.to_owned(),
        // Definisjonsmengden hører til funksjonen; et intervall som argument finnes ikke lenger.
        [_, _] => return invalid(msg!("cas.intervalRemoved")),
        _ => return Err(wrong()),
    };
    let kinds: &[PointKind] = match command {
        Command::Roots => {
            return match crate::roots(&f, &var, None) {
                Ok(list) => Ok(Expr::List(list)),
                // Uendelig mange nullpunkter: den generelle løsningen, på samme form som
                // `Løs(f = 0)` (`x = k·π (k ∈ ℤ)`). En halvåpen definisjonsmengde gir grenser på
                // `k`: `Løs({f = 0, x ≥ 0}, x)` gir `x = k·π (k ∈ ℤ, k ≥ 0)`.
                Err(CasError::Unsupported(m))
                    if m.code == msg!("cas.infinitelyManyPoints").code =>
                {
                    general_zeros(&f, &var, wrong)
                }
                Err(e) => Err(e),
            };
        }
        Command::Inflection => return Ok(Expr::List(crate::inflection_points(&f, &var, None)?)),
        Command::LocalMaximum => &[PointKind::Maximum],
        Command::LocalMinimum => &[PointKind::Minimum],
        Command::StationaryInflection => &[PointKind::Terrace],
        // Et terrassepunkt er ikke et ekstremalpunkt; det finnes bare via `Terrassepunkt`.
        _ => &[PointKind::Maximum, PointKind::Minimum],
    };
    let found = match crate::stationary_points(&f, &var, None, None, kinds) {
        Ok(found) => found,
        Err(CasError::Unsupported(m))
            if m.code == msg!("cas.infinitelyManyPoints").code
                && !kinds.contains(&PointKind::Terrace) =>
        {
            return general_extrema(&f, &var, kinds).map_err(|e| match e {
                CasError::Unsupported(_) => CasError::Unsupported(m),
                other => other,
            });
        }
        Err(e) => return Err(e),
    };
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

/// Topp- og bunnpunktene som familier med heltallsparameter: `(π/2 + k·2π, 1)` med `k ∈ ℤ`.
/// Typen står foran punktet når flere typer er med, som i den endelige listen.
fn general_extrema(f: &Expr, var: &str, kinds: &[PointKind]) -> Result<Expr> {
    let node = crate::function_node(f)?;
    let strict = crate::given_domain(f).is_some();
    let domain = crate::domain_of(f, var)?;
    let Some(families) = crate::analysis::periodic::extrema(&node, var, (&domain, strict))? else {
        return unsupported(msg!("cas.infinitelyManyPoints"));
    };
    let mut known = f.free_symbols();
    known.insert(var.to_owned());
    let Some(name) = angle::PERIODIC_NAMES.iter().find(|n| !known.contains(**n)) else {
        return unsupported(msg!("cas.infinitelyManyPoints"));
    };
    let k = crate::node::sym(name);
    let labelled = kinds.len() > 1;
    let mut items = Vec::new();
    for family in families {
        let Some(kind) = family.kind.filter(|k| kinds.contains(k)) else { continue };
        let x = crate::simplify::expand(&family.x.subs(&family.param, &k))?;
        // Verdien er den samme for hele familien: regn den ut for `k = 0` og kontroller resten.
        let at = |i: i64| family.value.subs(&family.param, &crate::node::n(i));
        let y = crate::simplify::simplify(&at(0))?;
        let same = |i: i64| {
            let (a, b) = (crate::numeric::value(&at(i)), crate::numeric::value(&y));
            a.zip(b).is_some_and(|(a, b)| (a - b).abs() <= 1e-9 * (1.0 + b.abs()))
        };
        if y.has_symbols() || ![1, 2, 3, -1, -2].into_iter().all(same) {
            return unsupported(msg!("cas.infinitelyManyPoints"));
        }
        let point = Expr::Tuple(vec![crate::convert::to_expr(&x)?, crate::convert::to_expr(&y)?]);
        let item = match labelled {
            true => Expr::equation(Expr::symbol(label(kind)), point),
            false => point,
        };
        let mut args = vec![item];
        for c in family.limits.constraints(&k) {
            args.push(crate::condition::relation(&c)?);
        }
        args.push(Expr::call(angle::INTEGER, vec![Expr::symbol(*name)]));
        items.push(Expr::call(crate::condition::WHEN, args));
    }
    Ok(Expr::List(items))
}

/// Den generelle løsningen av `f = 0`, som `Løs` skriver den. Har funksjonen en definisjonsmengde
/// med grenser på den ukjente, følger de med som i `Løs({f = 0, x ≥ 0}, x)`.
fn general_zeros(f: &Expr, var: &str, wrong: Wrong) -> Result<Expr> {
    let body = crate::body(f)?;
    let equation = Expr::equation(body.clone(), Expr::int(0));
    if let Some(domain) = crate::given_domain(f) {
        let Some(bounds) = restricted_solve(f, &[], domain) else {
            return unsupported(msg!("cas.infinitelyManyPoints"));
        };
        return solve(Command::Solve, &equation, &bounds, wrong);
    }
    let vars = [var.to_owned()];
    let mut list = crate::solve_assuming(&equation, &vars, Domain::Real, &Assumptions::new())?;
    angle::mark_periodic(&mut list, &equation, &vars);
    Ok(solutions(list))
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
    let (body, hint) = function(f)?;
    let var = variable_of(&body, hint)?;
    crate::tangent(&keep_domain(f, body), &var, at)
}

fn limit(first: &Expr, rest: &[Expr], wrong: Wrong) -> Result<Expr> {
    let (f, hint) = function(first)?;
    // Siste argument `+` eller `-` (tekst fra parseren) velger ensidig grense.
    let (rest, above) = match rest {
        [_, _, Expr::Text(t)] => match t.as_str() {
            "+" => (&rest[..2], Some(true)),
            "-" | "−" => (&rest[..2], Some(false)),
            _ => return Err(CasError::InvalidInput(msg!("cas.limitSide"))),
        },
        [_, _, _] => return Err(CasError::InvalidInput(msg!("cas.limitSide"))),
        _ => (rest, None),
    };
    match rest {
        [a] => crate::limit_side(&f, &variable_of(&f, hint)?, a, above),
        [v, a] => crate::limit_side(&f, symbol(v).ok_or_else(wrong)?, a, above),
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
