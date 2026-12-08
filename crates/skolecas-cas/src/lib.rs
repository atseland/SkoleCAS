//! Symbolsk motor: eksakt regning, forenkling, løsning, derivasjon og integrasjon.
//!
//! Alle funksjonene tar og gir [`Expr`]. Internt oversettes uttrykkene til en kanonisk form med
//! eksakte brøker. Desimaltall i inndata tolkes eksakt (`0.1` er 1/10); bruk [`numeric`] eller
//! [`Mode::Numeric`] for desimalsvar. CAS-radene i `skolecas-api` skriver svaret med desimaler når
//! raden har desimaltall ([`decimalize`], brukerens valg 2026-12-07).
//!
//! ```
//! use skolecas_expr::{parse, to_text};
//!
//! let e = parse("x^2 - 5x + 6").unwrap();
//! assert_eq!(to_text(&skolecas_cas::factor(&e).unwrap()), "(x - 3)*(x - 2)");
//! let d = skolecas_cas::derivative(&e, "x", 1).unwrap();
//! assert_eq!(to_text(&d), "2*x - 5");
//! ```

mod analysis;
mod angle;
mod arith;
mod budget;
mod calculus;
mod command;
mod condition;
mod constraint;
mod convert;
mod error;
mod factor;
mod funcs;
mod graph;
mod growth;
mod inequality;
mod integrate;
mod interval;
mod linear;
mod matrix;
mod mpoly;
mod node;
mod numeric;
mod ode;
mod order;
mod partial;
mod placeholder;
mod precise;
mod reduce;
mod school;
mod series;
mod sign;
mod simplify;
mod solve;
mod taylor;
mod upoly;
mod vector;
mod verify;

use crate::error::unsupported;
use skolecas_expr::msg;
use skolecas_expr::{BinaryOp, EmptyEnv, Expr, Piece, eval_f64, is_builtin_function};

pub use analysis::PointKind;
pub use angle::{degree_decimal, degree_solutions, periodic_parts, signed_terms};
pub use command::command_names;
pub use command::{Mode, Where, command_op, eval_command, eval_graph, is_command};
pub use condition::{
    ALL, Assumptions, Sign, SplitAnswer, all_unknowns, display_latex, display_text, has_conditions,
    join_solutions, solution_groups, split_condition,
};
pub use constraint::computed_scope;
pub use error::{CasError, Result};
pub use graph::{
    GraphPoint, GraphPoints, MAX_FAMILY_POINTS, PointFamily, Wanted, graph_points, graph_points_in,
};
pub use numeric::{decimalize, has_decimal};
pub use order::with_display_order;

/// Har et kall siden forrige [`clear_approximation`] regnet noe numerisk fordi motoren ikke fant
/// eksakt form (et integral uten elementær antiderivert, en grense funnet numerisk)? Merket
/// gjelder tråden og leses av kalleren, som bestemmer hvordan svaret vises.
pub fn was_approximated() -> bool {
    budget::peek_approximated()
}

/// Sett merket til `value`; brukes av en kaller som husker et svar sammen med merket.
pub fn set_approximation(value: bool) {
    budget::set_approximated(value);
}

/// Nullstill merket før et nytt spørsmål.
pub fn clear_approximation() {
    budget::set_approximated(false);
}
pub use ode::{OdeNames, ode_names};
pub use partial::partial_fractions;
pub use reduce::{balanced, reduce};
pub use series::{product, sum};
pub use solve::{Domain, Solution};
pub use vector::lower as lower_vectors;

use node::Node;

/// Bruk `f` på hver algebraisk del av likninger, ulikheter, lister og definisjoner.
fn map_parts(expr: &Expr, f: &dyn Fn(Node) -> Result<Expr>) -> Result<Expr> {
    let go = |e: &Expr| map_parts(e, f);
    let all = |v: &[Expr]| v.iter().map(go).collect::<Result<Vec<_>>>();
    Ok(match expr {
        Expr::Equation { lhs, rhs } => Expr::equation(go(lhs)?, go(rhs)?),
        Expr::Relation { op, lhs, rhs } => Expr::relation(*op, go(lhs)?, go(rhs)?),
        Expr::Binary { op: op @ (BinaryOp::And | BinaryOp::Or), lhs, rhs } => {
            Expr::binary(*op, go(lhs)?, go(rhs)?)
        }
        Expr::List(v) => Expr::List(all(v)?),
        Expr::Tuple(v) => Expr::Tuple(all(v)?),
        Expr::Interval { start, end, start_closed, end_closed } => Expr::Interval {
            start: Box::new(go(start)?),
            end: Box::new(go(end)?),
            start_closed: *start_closed,
            end_closed: *end_closed,
        },
        Expr::Assign { name, params, pieces } => Expr::Assign {
            name: name.clone(),
            params: params.clone(),
            pieces: pieces
                .iter()
                .map(|p| Ok(Piece::new(go(&p.value)?, p.condition.clone())))
                .collect::<Result<_>>()?,
        },
        Expr::Text(_) => expr.clone(),
        Expr::Call { name, .. } if name == condition::ALL => expr.clone(),
        Expr::Call { name, args } if name == condition::WHEN => {
            let mut out = Vec::with_capacity(args.len());
            for (i, a) in args.iter().enumerate() {
                match a {
                    Expr::Call { name, .. } if i > 0 && name == angle::DEGREES => {
                        out.push(a.clone())
                    }
                    Expr::Call { name, args } if i > 0 && name == angle::INTEGER => {
                        let inner = all(args)?;
                        // Et tall satt inn for heltallsparameteren velger ett medlem av familien.
                        match inner.as_slice() {
                            [k] if k.free_symbols().is_empty() => {
                                if !eval_f64(k, &EmptyEnv).is_ok_and(|v| v.fract() == 0.0) {
                                    return error::invalid(msg!("cas.periodInteger"));
                                }
                            }
                            _ => out.push(Expr::call(name.clone(), inner)),
                        }
                    }
                    _ => {
                        let c = go(a)?;
                        // Betingelser som er blitt tall som stemmer, faller bort.
                        if i == 0
                            || !(c.free_symbols().is_empty() && eval_f64(&c, &EmptyEnv) == Ok(1.0))
                        {
                            out.push(c);
                        }
                    }
                }
            }
            if out.len() == 1 { out.remove(0) } else { Expr::call(name.clone(), out) }
        }
        other if matrix::involves(other) => matrix::apply(other, f)?,
        other => f(convert::from_expr(other)?)?,
    })
}

/// Funksjonsuttrykket i `f(x) = …`, `y = …` eller et rent uttrykk.
fn body(expr: &Expr) -> Result<&Expr> {
    match expr {
        Expr::Assign { name, pieces, .. } => match Piece::only(name, pieces) {
            Ok(piece) => Ok(&piece.value),
            Err(message) => unsupported(message),
        },
        Expr::Equation { lhs, rhs } if matches!(&**lhs, Expr::Symbol(s) if s == "y") => Ok(rhs),
        Expr::Equation { lhs, rhs } if function_head(lhs).is_some() => Ok(rhs),
        Expr::Equation { .. } | Expr::Relation { .. } | Expr::List(_) => {
            error::invalid(msg!("cas.expectedFunction"))
        }
        other => Ok(other),
    }
}

/// Parameteren i et funksjonshode `f(x)`. Inne i en kommando leses `f(x) = …` som en likning.
fn function_head(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Call { name, args } if !is_builtin_function(name) => match args.as_slice() {
            [Expr::Symbol(p)] => Some(p),
            _ => None,
        },
        _ => None,
    }
}

/// Komponentene når uttrykket (eller funksjonsdefinisjonen) er en vektor.
fn vector_parts(expr: &Expr) -> Option<&[Expr]> {
    match body(expr).ok()? {
        Expr::Tuple(v) => Some(v),
        _ => None,
    }
}

fn function_node(expr: &Expr) -> Result<Node> {
    convert::from_expr(body(expr)?)
}

/// Forenkle: regn eksakt, slå sammen like ledd, forkort brøker og bruk kjente identiteter.
pub fn simplify(expr: &Expr) -> Result<Expr> {
    budget::run(&[expr], || map_parts(expr, &|n| convert::to_expr(&simplify::simplify(&n)?)))
}

/// Er en sammenligning mellom uttrykk uten ukjente (`2^40 > 3^25`, `1/3 = 2/6`, også satt sammen
/// med `¬`, `∧` og `∨`) sann? Regnet eksakt. `None` når den har ukjente, ikke er en sammenligning
/// eller ikke kan avgjøres.
pub fn decide(expr: &Expr) -> Option<bool> {
    fn comparison(e: &Expr) -> bool {
        match e {
            Expr::Relation { .. } | Expr::Equation { .. } => true,
            Expr::Unary { op: skolecas_expr::UnaryOp::Not, expr } => comparison(expr),
            Expr::Binary { op: BinaryOp::And | BinaryOp::Or, lhs, rhs } => {
                comparison(lhs) && comparison(rhs)
            }
            _ => false,
        }
    }
    if !comparison(expr) || !expr.free_symbols().is_empty() {
        return None;
    }
    budget::run(&[expr], || convert::truth(expr)).ok().flatten()
}

/// Multipliser ut parenteser.
pub fn expand(expr: &Expr) -> Result<Expr> {
    budget::run(&[expr], || {
        map_parts(expr, &|n| {
            let spread = simplify::expand(&n)?;
            let combined = simplify::simplify(&spread)?;
            // Går nevneren helt opp, brukes den forkortede formen.
            let polynomial = !combined.any(&|x| {
                matches!(x, Node::Pow(b, e)
                if b.has_symbols() && e.as_num().is_some_and(num_traits::Signed::is_negative))
            });
            let result = if polynomial { simplify::expand(&combined)? } else { spread };
            convert::to_expr(&result)
        })
    })
}

/// Faktoriser over de rasjonale tallene. Heltall primtallsfaktoriseres.
pub fn factor(expr: &Expr) -> Result<Expr> {
    budget::run(&[expr], || map_parts(expr, &|n| factor::factor(&n)))
}

/// `navn = verdi` på øverste nivå er en likning når den skal løses.
fn as_equations(expr: &Expr) -> Expr {
    match expr {
        Expr::Assign { name, params: None, .. } => match expr.assigned_value() {
            Some(value) => Expr::equation(Expr::symbol(name.clone()), value.clone()),
            None => expr.clone(),
        },
        Expr::Assign { .. } => expr.assigned_value().unwrap_or(expr).clone(),
        Expr::List(v) => Expr::List(v.iter().map(as_equations).collect()),
        Expr::Binary { op: op @ (BinaryOp::And | BinaryOp::Or), lhs, rhs } => {
            Expr::binary(*op, as_equations(lhs), as_equations(rhs))
        }
        other => other.clone(),
    }
}

fn is_inequality(e: &Expr) -> bool {
    match e {
        Expr::Relation { .. } => true,
        Expr::Binary { op: BinaryOp::And | BinaryOp::Or, lhs, rhs } => {
            is_inequality(lhs) || is_inequality(rhs)
        }
        _ => false,
    }
}

fn unknown(expr: &Expr, vars: &[String]) -> Result<String> {
    match vars {
        [] => solve::default_variable(&expr.free_symbols()),
        [v] => Ok(v.clone()),
        _ => error::unsupported(msg!("cas.oneVariableInequality")),
    }
}

/// Løs en likning, ulikhet eller et system (liste, eller likninger bundet med «og») over de
/// reelle tallene. Tom `vars` velger ukjente automatisk.
pub fn solve(expr: &Expr, vars: &[String]) -> Result<Vec<Solution>> {
    solve_in(expr, vars, Domain::Real)
}

/// Som [`solve()`], men med valgfritt tallområde.
pub fn solve_in(expr: &Expr, vars: &[String], domain: Domain) -> Result<Vec<Solution>> {
    solve_assuming(expr, vars, domain, &Assumptions::default())
}

/// Som [`solve_in`], med antakelser om fortegnet til symbolene. Betingelser som følger av
/// antakelsene vises ikke, og løsninger som strider mot dem faller bort.
pub fn solve_assuming(
    expr: &Expr,
    vars: &[String],
    domain: Domain,
    assumptions: &Assumptions,
) -> Result<Vec<Solution>> {
    budget::run(&[expr], || {
        let expr = as_equations(expr);
        let one_equation = match &expr {
            Expr::List(items) => items.len() == 1,
            Expr::Binary { op: BinaryOp::And | BinaryOp::Or, .. } => false,
            e => !is_inequality(e),
        };
        if !assumptions.is_empty() && !one_equation {
            return error::unsupported(msg!("cas.assumptionOneEquation"));
        }
        match &expr {
            Expr::List(items) if items.len() == 1 => {
                solve_assuming(&items[0], vars, domain, assumptions)
            }
            Expr::List(items) if items.iter().any(is_inequality) => {
                inequality::solve_inequality(&expr, &unknown(&expr, vars)?)
            }
            Expr::List(items) => solve::system(items, vars),
            e if is_inequality(e) => inequality::solve_inequality(e, &unknown(e, vars)?),
            Expr::Binary { op: BinaryOp::And, .. } => {
                let mut parts = Vec::new();
                command::leaves(&expr, BinaryOp::And, &mut parts);
                let parts: Vec<Expr> = parts.into_iter().cloned().collect();
                solve::system(&parts, vars)
            }
            Expr::Binary { op: BinaryOp::Or, .. } => {
                let mut parts = Vec::new();
                command::leaves(&expr, BinaryOp::Or, &mut parts);
                let var = unknown(&expr, vars)?;
                let mut out: Vec<Solution> = Vec::new();
                for p in parts {
                    for s in solve::single(p, &var, domain, assumptions)? {
                        if !out.contains(&s) {
                            out.push(s);
                        }
                    }
                }
                Ok(out)
            }
            _ if vars.len() > 1 => solve::system(std::slice::from_ref(&expr), vars),
            _ => {
                let var = unknown(&expr, vars)?;
                match solve::linear_cases(&expr, &var, domain, assumptions)? {
                    Some(cases) => Ok(cases),
                    None => solve::single(&expr, &var, domain, assumptions),
                }
            }
        }
    })
}

/// Numeriske løsninger av en likning eller et system.
pub fn nsolve(expr: &Expr, vars: &[String]) -> Result<Vec<Solution>> {
    budget::run(&[expr], || match as_equations(expr) {
        Expr::List(items) if items.len() > 1 => solve::numeric_system(&items, vars),
        Expr::List(items) if items.len() == 1 => nsolve(&items[0], vars),
        e => solve::numeric_roots(&e, &unknown(&e, vars)?, None),
    })
}

/// Numerisk løsning med Newtons metode fra `start`.
pub fn nsolve_near(expr: &Expr, var: &str, start: f64) -> Result<Vec<Solution>> {
    budget::run(&[expr], || solve::numeric_near(&as_equations(expr), var, start))
}

/// Alle numeriske løsninger i `[a, b]`.
pub fn nsolve_interval(expr: &Expr, var: &str, a: f64, b: f64) -> Result<Vec<Solution>> {
    budget::run(&[expr], || solve::numeric_roots(&as_equations(expr), var, Some((a, b))))
}

/// Den deriverte av orden `order`, forenklet.
pub fn derivative(expr: &Expr, var: &str, order: u32) -> Result<Expr> {
    if let Some(r) = vector::componentwise(vector_parts(expr), &|c| derivative(c, var, order)) {
        return r;
    }
    budget::run(&[expr], || {
        convert::to_expr(&calculus::derivative(&function_node(expr)?, var, order)?)
    })
}

/// En antiderivert (uten integrasjonskonstant).
pub fn integrate(expr: &Expr, var: &str) -> Result<Expr> {
    if let Some(r) = vector::componentwise(vector_parts(expr), &|c| integrate(c, var)) {
        return r;
    }
    budget::run(&[expr], || {
        convert::to_expr(&integrate::antiderivative(&function_node(expr)?, var)?)
    })
}

/// Bestemt integral. Eksakt når en antiderivert finnes, ellers et desimaltall.
pub fn integrate_definite(expr: &Expr, var: &str, a: &Expr, b: &Expr) -> Result<Expr> {
    if let Some(r) =
        vector::componentwise(vector_parts(expr), &|c| integrate_definite(c, var, a, b))
    {
        return r;
    }
    budget::run(&[expr, a, b], || {
        let body = body(expr)?;
        if solve::has_unreal_constant(body) {
            return Err(CasError::Undefined);
        }
        let f = convert::from_expr(body)?;
        let mut conditions = Vec::new();
        constraint::as_written(body, var, &mut conditions);
        let (value, exact) = integrate::definite(
            &f,
            &conditions,
            var,
            &convert::from_expr(a)?,
            &convert::from_expr(b)?,
        )?;
        let value = convert::to_expr(&value)?;
        if exact { Ok(value) } else { numeric::approximate(&value, 12) }
    })
}

/// Grenseverdien av `expr` når `var` går mot `point` (kan være `∞`).
pub fn limit(expr: &Expr, var: &str, point: &Expr) -> Result<Expr> {
    limit_side(expr, var, point, None)
}

/// Som [`limit`]. `above` er `Some(true)` for grensen ovenfra, `Some(false)` nedenfra.
pub fn limit_side(expr: &Expr, var: &str, point: &Expr, above: Option<bool>) -> Result<Expr> {
    if let Some(r) =
        vector::componentwise(vector_parts(expr), &|c| limit_side(c, var, point, above))
    {
        return r;
    }
    budget::run(&[expr, point], || {
        if solve::has_unreal_constant(body(expr)?) {
            return Err(CasError::NoLimit);
        }
        let point = convert::from_expr(point)?;
        let mut conditions = Vec::new();
        constraint::as_written(body(expr)?, var, &mut conditions);
        calculus::require_defined_towards(&conditions, var, &point)?;
        let f = function_node(expr)?;
        let (value, exact) = match above {
            None => calculus::limit(&f, var, &point)?,
            Some(above) => calculus::limit_from(&f, var, &point, above)?,
        };
        if solve::is_unreal(&value) {
            return Err(CasError::NoLimit);
        }
        let value = convert::to_expr(&value)?;
        if exact { Ok(value) } else { numeric::approximate(&value, 6) }
    })
}

/// Sett inn `value` for `var` og forenkle.
pub fn substitute(expr: &Expr, var: &str, value: &Expr) -> Result<Expr> {
    budget::run(&[expr, value], || substitute_all(expr, &[(var.to_owned(), value.clone())]))
}

/// Sett inn flere verdier samtidig.
pub fn substitute_all(expr: &Expr, values: &[(String, Expr)]) -> Result<Expr> {
    budget::run(&values.iter().map(|(_, e)| e).chain([expr]).collect::<Vec<_>>(), || {
        // Midlertidige navn gjør innsettingen samtidig.
        let values: Vec<(String, Node)> = values
            .iter()
            .map(|(v, e)| Ok((v.clone(), convert::from_expr(e)?)))
            .collect::<Result<_>>()?;
        map_parts(expr, &|mut n| {
            for (i, (v, _)) in values.iter().enumerate() {
                n = n.subs(v, &node::sym(&placeholder::simultaneous(i)));
            }
            for (i, (_, x)) in values.iter().enumerate() {
                n = n.subs(&placeholder::simultaneous(i), x);
            }
            convert::to_expr(&simplify::simplify(&n)?)
        })
    })
}

/// Løs en differensiallikning. Første argument er likningen, resten betingelser (`y(0) = 3`) og
/// eventuelt variabelen. Svaret er `y = …`, eller en liste når det er flere grener eller
/// løsninger konstanten ikke gir.
pub fn solve_ode(args: &[Expr]) -> Result<Expr> {
    budget::run(&args.iter().collect::<Vec<_>>(), || ode::solve(args))
}

/// Desimaltilnærming med `digits` gjeldende siffer (1–15).
pub fn numeric(expr: &Expr, digits: u8) -> Result<Expr> {
    budget::run(&[expr], || {
        let exact = simplify(expr)?;
        numeric::approximate(&exact, digits.clamp(1, 15))
    })
}

/// Definisjonsbetingelsene til en funksjon: de implisitte slik den er skrevet, og den
/// definisjonsmengden brukeren ga den (`f(x) := …, 0 <= x < 5`), i samme form.
fn domain_of(expr: &Expr, var: &str) -> Result<Vec<constraint::Constraint>> {
    let body = body(expr)?;
    if solve::has_unreal_constant(body) {
        return Err(CasError::Undefined);
    }
    let mut out = Vec::new();
    constraint::as_written(body, var, &mut out);
    if let Some(domain) = given_domain(expr) {
        constraint::given(domain, &mut out)?;
    }
    Ok(out)
}

/// Endene av den oppgitte definisjonsmengden, som tall og som eksakte uttrykk. En ende som mangler
/// eller ikke kan regnes ut, er `None`.
struct Ends {
    lower: Option<(f64, Expr)>,
    upper: Option<(f64, Expr)>,
}

impl Ends {
    /// Intervallet det kan letes numerisk i, når begge endene er endelige.
    fn range(&self) -> Option<(f64, f64)> {
        let (a, b) = (self.lower.as_ref()?.0, self.upper.as_ref()?.0);
        (a < b).then_some((a, b))
    }
}

/// Definisjonsmengden brukeren ga funksjonen. En delt forskrift har ingen felles mengde, og
/// kommandoene avviser den før de kommer hit (se [`body`]).
fn given_domain(expr: &Expr) -> Option<&Expr> {
    match expr {
        Expr::Assign { pieces, .. } => match pieces.as_slice() {
            [Piece { condition: Some(domain), .. }] => Some(domain),
            _ => None,
        },
        _ => None,
    }
}

fn given_ends(expr: &Expr, var: &str) -> Option<Ends> {
    let domain = given_domain(expr)?;
    let bounds = skolecas_expr::domain::bounds(domain, var).ok()?;
    let value = |b: Option<skolecas_expr::domain::Bound>| {
        let e = b?.value;
        let exact = simplify::simplify(&convert::from_expr(&e).ok()?).ok()?;
        Some((numeric::value(&exact)?, e))
    };
    Some(Ends { lower: value(bounds.lower), upper: value(bounds.upper) })
}

/// Området et numerisk søk går over for funksjonen `expr`: endene av definisjonsmengden den har,
/// og `view` på en side som mangler en ende (eller på begge, uten definisjonsmengde). `None` når
/// det mangler en ende og det ikke finnes noe utsnitt, eller området er tomt.
fn search_area(expr: &Expr, var: &str, view: Option<(f64, f64)>) -> Option<(f64, f64)> {
    let ends = given_ends(expr, var);
    let end = |own: Option<&(f64, Expr)>, seen: Option<f64>| own.map(|(v, _)| *v).or(seen);
    let a = end(ends.as_ref().and_then(|e| e.lower.as_ref()), view.map(|v| v.0))?;
    let b = end(ends.as_ref().and_then(|e| e.upper.as_ref()), view.map(|v| v.1))?;
    (a < b).then_some((a, b))
}

/// Nullpunktene til en funksjon som likninger `x = …`, eventuelt bare i et intervall. Er noen av
/// dem funnet numerisk, merkes svaret tilnærmet ([`was_approximated`]).
pub fn roots(expr: &Expr, var: &str, range: Option<(f64, f64)>) -> Result<Vec<Expr>> {
    let found = roots_found(expr, var, range)?;
    if found.iter().any(|r| !r.exact) {
        budget::mark_approximated();
    }
    found.iter().map(|r| Ok(Expr::equation(Expr::symbol(var), r.to_expr()?))).collect()
}

/// Lot ikke likningen seg løse for hele tallinja: ingen eksakt form, eller uendelig mange løsninger?
/// Da letes det i definisjonsmengden, hvis funksjonen har en.
fn is_open_ended<T>(found: &Result<T>) -> bool {
    match found {
        Err(CasError::CannotSolve) => true,
        Err(CasError::Unsupported(m)) => m.code == msg!("cas.infinitelyManyPoints").code,
        _ => false,
    }
}

/// Nullpunktene til [`roots`] som løsninger, med det de vet om hvor eksakte de er.
fn roots_found(expr: &Expr, var: &str, range: Option<(f64, f64)>) -> Result<Vec<solve::Root>> {
    budget::run(&[expr], || {
        let body = body(expr)?;
        let (f, domain) = (function_node(expr)?, domain_of(expr, var)?);
        // Også en definisjonsmengde med begge ender er et intervall funksjonen kan være null på.
        let stretch_range = range.or_else(|| given_ends(expr, var).and_then(|e| e.range()));
        if let Some(range) = stretch_range
            && let Some((from, to)) = solve::zero_stretch(&f, var, &domain, range)
        {
            return Err(CasError::Unsupported(msg!("cas.zeroOnInterval", from = from, to = to)));
        }
        let mut found = analysis::roots(&f, var, range, &domain);
        // Med en oppgitt definisjonsmengde løses likningen først eksakt, og mengden fjerner
        // løsningene utenfor. Går det ikke, letes det numerisk i mengden.
        let mut range = range;
        if range.is_none()
            && is_open_ended(&found)
            && let Some(inside) = given_ends(expr, var).and_then(|e| e.range())
        {
            range = Some(inside);
            found = analysis::roots(&f, var, range, &domain);
        }
        // Et numerisk søk uten treff er ikke et bevis for at det ikke finnes nullpunkter.
        match (found, range) {
            (Ok(list), Some((a, b)))
                if list.is_empty() && !solve::proves_no_roots(body, var, (a, b)) =>
            {
                Err(solve::nothing_found(a, b))
            }
            (Err(CasError::CannotSolve), None) if solve::search_is_empty(body, var) => {
                let (a, b) = solve::SEARCHED;
                Err(solve::nothing_found(a, b))
            }
            (found, _) => found,
        }
    })
}

/// Lokale topp- og bunnpunkter. Med `range` er funksjonen definert på det lukkede intervallet, og
/// endepunktene teller med.
pub fn extrema(expr: &Expr, var: &str, range: Option<(f64, f64)>) -> Result<Vec<Expr>> {
    let ends = range.map(|(a, b)| (bound(a), bound(b)));
    let kinds = [PointKind::Maximum, PointKind::Minimum];
    let points = stationary_points(expr, var, range, ends.as_ref().map(|(a, b)| (a, b)), &kinds)?;
    Ok(points.into_iter().map(|(_, point)| point).collect())
}

/// Endepunktet `v` som uttrykk: et helt tall er eksakt.
fn bound(v: f64) -> Expr {
    let positive = if v.fract() == 0.0 && v.abs() < 1e15 {
        Expr::int(v.abs() as i64)
    } else {
        skolecas_expr::Number::decimal(v.abs()).map_or(Expr::int(0), Expr::Number)
    };
    if v < 0.0 { Expr::negate(positive) } else { positive }
}

/// Punktene av typene `wanted` (topp, bunn, terrasse) i stigende rekkefølge etter `x`, med typen
/// hvert har. `ends` er endepunktene av det lukkede intervallet `range`; uten dem er
/// definisjonsmengden slik uttrykket er skrevet, eller den oppgitte mengden funksjonen har. Bare
/// et lukket endepunkt av mengden er et punkt.
pub fn stationary_points(
    expr: &Expr,
    var: &str,
    range: Option<(f64, f64)>,
    ends: Option<(&Expr, &Expr)>,
    wanted: &[PointKind],
) -> Result<Vec<(PointKind, Expr)>> {
    budget::run(&[expr], || {
        let root = |e: &Expr| -> Result<solve::Root> {
            let value = simplify::simplify(&convert::from_expr(e)?)?;
            numeric::value(&value).ok_or(CasError::Undefined)?;
            Ok(solve::Root::exact(value))
        };
        let (mut range, mut found_ends) = (range, [None, None]);
        if let Some((a, b)) = ends {
            found_ends = [Some(root(a)?), Some(root(b)?)];
        } else if let Some(given) = given_ends(expr, var) {
            range = range.or(given.range());
            found_ends = [given.lower, given.upper].map(|end| end.and_then(|(_, e)| root(&e).ok()));
        }
        let found = analysis::stationary(
            &function_node(expr)?,
            var,
            range,
            found_ends,
            &domain_of(expr, var)?,
            wanted,
        )?;
        Ok(found.into_iter().map(|c| (c.kind, c.point)).collect())
    })
}

/// Vendepunkter.
pub fn inflection_points(expr: &Expr, var: &str, range: Option<(f64, f64)>) -> Result<Vec<Expr>> {
    budget::run(&[expr], || {
        let range = range.or_else(|| given_ends(expr, var).and_then(|e| e.range()));
        analysis::inflections(&function_node(expr)?, var, range, &domain_of(expr, var)?)
    })
}

/// Tangenten i `var = at`, som likningen `y = …`.
pub fn tangent(expr: &Expr, var: &str, at: &Expr) -> Result<Expr> {
    budget::run(&[expr, at], || {
        let at = convert::from_expr(at)?;
        let conditions = domain_of(expr, var)?;
        let root = solve::Root::exact(at.clone());
        if !conditions.iter().all(|c| c.holds(var, &root)) {
            return Err(CasError::Undefined);
        }
        analysis::tangent(&function_node(expr)?, var, &at)
    })
}
