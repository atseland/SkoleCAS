//! Symbolsk motor: eksakt regning, forenkling, løsning, derivasjon og integrasjon.
//!
//! Alle funksjonene tar og gir [`Expr`]. Internt oversettes uttrykkene til en kanonisk form med
//! eksakte brøker. Desimaltall i inndata tolkes eksakt (`0.1` er 1/10); bruk [`numeric`] eller
//! [`Mode::Numeric`] for desimalsvar.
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
mod convert;
mod error;
mod factor;
mod inequality;
mod integrate;
mod interval;
mod matrix;
mod mpoly;
mod node;
mod numeric;
// --- ode ---
mod ode;
// --- /ode ---
mod partial;
mod precise;
mod school;
mod series;
mod simplify;
mod solve;
mod taylor;
mod upoly;
mod verify;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::Signed;
use skolecas_expr::{BinaryOp, EmptyEnv, Env, Expr, eval_f64, is_builtin_function};

pub use angle::{degree_decimal, degree_solutions, periodic_parts, signed_terms};
pub use command::{Mode, eval_command, is_command};
// --- help ---
pub use command::command_names;
// --- /help ---
pub use condition::{Assumptions, Sign, display_latex, display_text};
pub use error::{CasError, Result};
// --- ode ---
pub use ode::{OdeNames, ode_names};
// --- /ode ---
pub use partial::partial_fractions;
pub use series::{product, sum};
pub use solve::{Domain, Solution};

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
        Expr::Assign { name, params, value } => {
            Expr::Assign { name: name.clone(), params: params.clone(), value: Box::new(go(value)?) }
        }
        Expr::Text(_) => expr.clone(),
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
                                    return error::invalid(
                                        "Parameteren i en periodisk løsning må være et helt tall.",
                                    );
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
        Expr::Assign { value, .. } => Ok(value),
        Expr::Equation { lhs, rhs } if matches!(&**lhs, Expr::Symbol(s) if s == "y") => Ok(rhs),
        Expr::Equation { lhs, rhs } if function_head(lhs).is_some() => Ok(rhs),
        Expr::Equation { .. } | Expr::Relation { .. } | Expr::List(_) => {
            error::invalid("Forventet en funksjon eller et uttrykk.")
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

fn function_node(expr: &Expr) -> Result<Node> {
    convert::from_expr(body(expr)?)
}

/// Forenkle: regn eksakt, slå sammen like ledd, forkort brøker og bruk kjente identiteter.
pub fn simplify(expr: &Expr) -> Result<Expr> {
    budget::run(&[expr], || map_parts(expr, &|n| convert::to_expr(&simplify::simplify(&n)?)))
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
        Expr::Assign { name, params: None, value } => {
            Expr::equation(Expr::symbol(name.clone()), (**value).clone())
        }
        Expr::Assign { value, .. } => (**value).clone(),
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
        _ => error::unsupported("Ulikheter kan bare løses for én variabel."),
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
            return error::unsupported(
                "Antakelser kan bare brukes på én likning. Skriv ulikhetene inn i lista i stedet.",
            );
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
            _ => solve::single(&expr, &unknown(&expr, vars)?, domain, assumptions),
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
    budget::run(&[expr], || {
        convert::to_expr(&calculus::derivative(&function_node(expr)?, var, order)?)
    })
}

/// En antiderivert (uten integrasjonskonstant).
pub fn integrate(expr: &Expr, var: &str) -> Result<Expr> {
    budget::run(&[expr], || {
        convert::to_expr(&integrate::antiderivative(&function_node(expr)?, var)?)
    })
}

/// Bestemt integral. Eksakt når en antiderivert finnes, ellers et desimaltall.
pub fn integrate_definite(expr: &Expr, var: &str, a: &Expr, b: &Expr) -> Result<Expr> {
    budget::run(&[expr, a, b], || {
        let body = body(expr)?;
        if solve::has_unreal_constant(body) {
            return Err(CasError::Undefined);
        }
        let f = convert::from_expr(body)?;
        let mut conditions = Vec::new();
        solve::constraints(body, var, &mut conditions);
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
    budget::run(&[expr, point], || {
        if solve::has_unreal_constant(body(expr)?) {
            return Err(CasError::NoLimit);
        }
        let (value, exact) =
            calculus::limit(&function_node(expr)?, var, &convert::from_expr(point)?)?;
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
        let temporary = |i: usize| format!("\u{1}s{i}");
        let values: Vec<(String, Node)> = values
            .iter()
            .map(|(v, e)| Ok((v.clone(), convert::from_expr(e)?)))
            .collect::<Result<_>>()?;
        map_parts(expr, &|mut n| {
            for (i, (v, _)) in values.iter().enumerate() {
                n = n.subs(v, &node::sym(&temporary(i)));
            }
            for (i, (_, x)) in values.iter().enumerate() {
                n = n.subs(&temporary(i), x);
            }
            convert::to_expr(&simplify::simplify(&n)?)
        })
    })
}

// --- ode ---
/// Løs en differensiallikning. Første argument er likningen, resten betingelser (`y(0) = 3`) og
/// eventuelt variabelen. Svaret er `y = …`, eller en liste når det er flere grener eller
/// løsninger konstanten ikke gir.
pub fn solve_ode(args: &[Expr]) -> Result<Expr> {
    budget::run(&args.iter().collect::<Vec<_>>(), || ode::solve(args))
}
// --- /ode ---

/// Desimaltilnærming med `digits` gjeldende siffer (1–15).
pub fn numeric(expr: &Expr, digits: u8) -> Result<Expr> {
    budget::run(&[expr], || {
        let exact = simplify(expr)?;
        numeric::approximate(&exact, digits.clamp(1, 15))
    })
}

/// Verdier for variablene ved stikkprøver.
struct Sample<'a>(&'a [String], f64);

impl Env for Sample<'_> {
    fn var(&self, name: &str) -> Option<f64> {
        let i = self.0.iter().position(|v| v == name)?;
        Some(self.1 * (1.0 + 0.377 * i as f64) + 0.113 * i as f64)
    }
}

fn agree_numerically(a: &Expr, b: &Expr) -> bool {
    let mut names = a.free_symbols();
    names.extend(b.free_symbols());
    let names: Vec<String> = names.into_iter().collect();
    let mut checked = 0;
    const POINTS: [f64; 13] = [
        0.3127, 0.7719, 1.2931, 2.4177, 3.8713, 5.5511, 17.337, 211.73, -0.4391, -1.6183, -2.9137,
        -23.119, -307.41,
    ];
    for x in POINTS {
        let env = Sample(&names, x);
        let (Ok(p), Ok(q)) = (eval_f64(a, &env), eval_f64(b, &env)) else { return false };
        if p.is_finite() != q.is_finite() {
            return false;
        }
        if p.is_finite() {
            if (p - q).abs() > 1e-9 * p.abs().max(q.abs()) + 1e-12 {
                return false;
            }
            checked += 1;
        }
    }
    checked >= 3 || (names.is_empty() && checked > 0)
}

/// Bygget kun av tall, symboler, `+`, `·` og heltallspotenser (og tallrøtter)?
fn is_algebraic(node: &Node) -> bool {
    match node {
        Node::Num(_) | Node::Sym(_) => true,
        Node::Add(a) | Node::Mul(a) => a.iter().all(is_algebraic),
        Node::Pow(b, e) => e
            .as_num()
            .is_some_and(|r| is_algebraic(b) && (r.is_integer() || matches!(**b, Node::Num(_)))),
        Node::Const(_) | Node::Func(..) | Node::Undefined => false,
    }
}

/// To algebraiske uttrykk sammenliknet i flere brøktallspunkter med høy presisjon. To
/// forskjellige uttrykk er praktisk talt aldri like i alle punktene.
fn equal_algebraic(p: &Node, q: &Node) -> Result<bool> {
    let mut names = p.symbols();
    names.extend(q.symbols());
    let mut checked = 0;
    for round in 0..60i64 {
        let (mut a, mut b) = (p.clone(), q.clone());
        for (k, name) in names.iter().enumerate() {
            let k = k as i64;
            let top = (round * 37 + k * 101 + 13) % 53 - 26;
            let value = node::ratio(if top == 0 { 27 } else { top }, 17 + (round + 3 * k) % 5);
            a = a.subs(name, &value);
            b = b.subs(name, &value);
        }
        // Rene brøktall sammenliknes helt eksakt.
        if let (Some(x), Some(y)) = (a.as_num(), b.as_num()) {
            if x != y {
                return Ok(false);
            }
            checked += 1;
            if checked == 6 || names.is_empty() {
                return Ok(true);
            }
            continue;
        }
        // Udefinerte punkter (divisjon med null, rot av negativt) hoppes over.
        let (Some(x), Some(y)) = (precise::evaluate(&a), precise::evaluate(&b)) else {
            continue;
        };
        let one = BigRational::from_integer(1.into());
        let scale = x.abs().max(y.abs()).max(one);
        let tolerance = scale / BigRational::from_integer(BigInt::from(1) << 300);
        if (x - y).abs() > tolerance {
            return Ok(false);
        }
        checked += 1;
        if checked == 6 || names.is_empty() {
            return Ok(true);
        }
    }
    Err(CasError::TooLarge)
}

/// Er de to uttrykkene (eller likningene) matematisk like? Når symbolsk forenkling ikke avgjør
/// det, brukes numeriske stikkprøver.
pub fn is_equal(a: &Expr, b: &Expr) -> Result<bool> {
    budget::run(&[a, b], || {
        match (a, b) {
            (Expr::Equation { .. }, Expr::Equation { .. }) => {
                let (p, q) = (convert::difference(a)?, convert::difference(b)?);
                if simplify::is_zero(&q) || simplify::is_zero(&p) {
                    return Ok(simplify::is_zero(&p) && simplify::is_zero(&q));
                }
                // Likningene er like når den ene er en konstant (≠ 0) ganger den andre.
                let ratio = simplify::simplify(&node::div(p, q))?;
                Ok(!ratio.has_symbols() && !ratio.is_zero())
            }
            (Expr::List(x), Expr::List(y)) | (Expr::Tuple(x), Expr::Tuple(y)) => {
                if x.len() != y.len() {
                    return Ok(false);
                }
                for (p, q) in x.iter().zip(y) {
                    if !is_equal(p, q)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            (Expr::Equation { .. }, _) | (_, Expr::Equation { .. }) => Ok(false),
            _ => {
                let (p, q) = (convert::from_expr(a)?, convert::from_expr(b)?);
                // For tall og rasjonale uttrykk avgjøres det med eksakte stikkprøver; flyttall
                // ville godtatt `10^20 = 10^20 + 1`, og utmultiplisering kan bli for stor.
                if is_algebraic(&p) && is_algebraic(&q) {
                    return equal_algebraic(&p, &q);
                }
                if simplify::is_zero(&node::sub(p.clone(), q.clone())) {
                    return Ok(true);
                }
                Ok(agree_numerically(&convert::to_expr(&p)?, &convert::to_expr(&q)?))
            }
        }
    })
}

/// Definisjonsbetingelsene til en funksjon slik den er skrevet.
fn domain_of(expr: &Expr, var: &str) -> Result<Vec<solve::Constraint>> {
    let body = body(expr)?;
    if solve::has_unreal_constant(body) {
        return Err(CasError::Undefined);
    }
    let mut out = Vec::new();
    solve::constraints(body, var, &mut out);
    Ok(out)
}

/// Nullpunktene til en funksjon som likninger `x = …`, eventuelt bare i et intervall.
pub fn roots(expr: &Expr, var: &str, range: Option<(f64, f64)>) -> Result<Vec<Expr>> {
    budget::run(&[expr], || {
        let body = body(expr)?;
        let found = analysis::roots(&function_node(expr)?, var, range, &domain_of(expr, var)?);
        // Et numerisk søk uten treff er ikke et bevis for at det ikke finnes nullpunkter.
        let found = match (found, range) {
            (Ok(list), Some((a, b)))
                if list.is_empty() && !solve::proves_no_roots(body, var, (a, b)) =>
            {
                return Err(solve::nothing_found(a, b));
            }
            (Err(CasError::CannotSolve), None) if solve::search_is_empty(body, var) => {
                let (a, b) = solve::SEARCHED;
                return Err(solve::nothing_found(a, b));
            }
            (found, _) => found?,
        };
        found.iter().map(|r| Ok(Expr::equation(Expr::symbol(var), r.to_expr()?))).collect()
    })
}

/// Lokale topp- og bunnpunkter.
pub fn extrema(expr: &Expr, var: &str, range: Option<(f64, f64)>) -> Result<Vec<Expr>> {
    budget::run(&[expr], || {
        analysis::extrema(&function_node(expr)?, var, range, &domain_of(expr, var)?)
    })
}

/// Vendepunkter.
pub fn inflection_points(expr: &Expr, var: &str, range: Option<(f64, f64)>) -> Result<Vec<Expr>> {
    budget::run(&[expr], || {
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
