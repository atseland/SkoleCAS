//! Periodiske løsninger og vinkler: «x = 30° + k·360° (k ∈ ℤ)».
//!
//! Løsningene beholdes som vanlige uttrykk, så de kan leses tilbake og regnes videre med. To
//! merker i [`condition::WHEN`] sier hvordan de skal vises: `Heltall(k)` at `k` er et vilkårlig
//! helt tall, og `Grader()` at tallene er vinkler målt i grader.

use std::collections::BTreeSet;

use skolecas_expr::{BinaryOp, EmptyEnv, Expr, Piece, UnaryOp, eval_f64, to_latex, to_text};

use crate::calculus;
use crate::condition::WHEN;
use crate::convert;
use crate::error::Result;
use crate::funcs::{self, TRIG};
use crate::node::{self, Node};
use crate::numeric;
use crate::placeholder;
use crate::simplify::simplify;
use crate::solve::{self, Solution};

/// Merket for en heltallsparameter.
pub(crate) const INTEGER: &str = "Heltall";
/// Merket for vinkler i grader.
pub(crate) const DEGREES: &str = "Grader";

pub(crate) const PERIODIC_NAMES: [&str; 8] = ["k", "n", "m", "j", "h", "p", "q", "r"];
const INVERSE: [&str; 5] = ["asin", "acos", "atan", "acot", "atan2"];

/// Merk løsningene med en heltallsparameter, og kall den `k` når navnet er ledig.
pub(crate) fn mark_periodic(solutions: &mut [Solution], question: &Expr, vars: &[String]) {
    let mut known: BTreeSet<String> = question.free_symbols();
    known.extend(vars.iter().cloned());
    let Some(name) = PERIODIC_NAMES.iter().find(|n| !known.contains(**n)) else { return };
    for s in solutions {
        let Solution::Values { values, conditions, .. } = s else { continue };
        let new: BTreeSet<String> = values
            .iter()
            .flat_map(|(_, e)| e.free_symbols())
            .filter(|s| !known.contains(s))
            .collect();
        let mut new = new.into_iter();
        let (Some(old), None) = (new.next(), new.next()) else { continue };
        if !crate::solve::PARAMETER_NAMES.contains(&old.as_str()) && !old.starts_with("n_") {
            continue;
        }
        for (_, e) in values.iter_mut() {
            *e = convert::rename(e, &old, &Expr::symbol(*name));
        }
        for c in conditions.iter_mut() {
            *c = convert::rename(c, &old, &Expr::symbol(*name));
        }
        conditions.push(Expr::call(INTEGER, vec![Expr::symbol(*name)]));
    }
}

/// Er betingelsen et merke og ikke en ulikhet?
pub(crate) fn is_marker(e: &Expr) -> bool {
    matches!(e, Expr::Call { name, .. } if name == INTEGER || name == DEGREES)
}

pub(crate) fn parameter(conditions: &[Expr]) -> Option<&str> {
    conditions.iter().find_map(|c| match c {
        Expr::Call { name, args } if name == INTEGER => match args.as_slice() {
            [Expr::Symbol(s)] => Some(s.as_str()),
            _ => None,
        },
        _ => None,
    })
}

fn has_call(e: &Expr, names: &[&str]) -> bool {
    matches!(e, Expr::Call { name, .. } if names.contains(&name.as_str()))
        || e.children().into_iter().any(|c| has_call(c, names))
}

// Gradmodus.

fn without_degrees(e: &Expr) -> Expr {
    match e {
        Expr::Unary { op: UnaryOp::Degree, expr } => without_degrees(expr),
        other => other.map_children(without_degrees),
    }
}

/// Står `var` bare inne i trigonometriske funksjoner, med argumenter `a·var + b` der `a` er et
/// brøktall? Da er den ukjente selv en vinkel.
fn only_angle(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Symbol(s) => s != var,
        Expr::Call { name, args } if funcs::is_trig(name) && args.len() == 1 => {
            let argument = without_degrees(&args[0]);
            if !argument.free_symbols().contains(var) {
                return true;
            }
            convert::from_expr(&argument)
                .and_then(|n| calculus::differentiate(&n, var))
                .and_then(|d| simplify(&d))
                .is_ok_and(|d| d.as_num().is_some())
        }
        other => other.children().into_iter().all(|c| only_angle(c, var)),
    }
}

/// Verdien slik den leses i gradmodus. Motoren regner med radianer, så en vinkel i grader som
/// inneholder `asin(c)` står som `180·asin(c)/π`; i gradmodus er det `asin(c)`.
fn degree_value(e: &Expr) -> Option<Expr> {
    if has_call(e, &TRIG) {
        return None;
    }
    if !has_call(e, &INVERSE) {
        return Some(e.clone());
    }
    let mut n = convert::from_expr(e).ok()?;
    let mut found: Vec<Node> = Vec::new();
    collect_inverses(&n, &mut found);
    for (i, f) in found.iter().enumerate() {
        let name = node::sym(&placeholder::inverse(i));
        let radians = node::mul(vec![node::ratio(1, 180), node::pi(), name]);
        n = n.replace(f, &radians);
    }
    let mut n = simplify(&n).ok()?;
    for (i, f) in found.iter().enumerate() {
        n = n.replace(&node::sym(&placeholder::inverse(i)), f);
    }
    convert::to_expr(&n).ok()
}

fn collect_inverses(n: &Node, out: &mut Vec<Node>) {
    if let Node::Func(name, _) = n
        && INVERSE.contains(&name.as_str())
    {
        if !out.contains(n) {
            out.push(n.clone());
        }
        return;
    }
    for c in n.children() {
        collect_inverses(c, out);
    }
}

/// Én løsning merket som vinkel i grader, eller `None` når den ikke er det.
fn degree_item(item: &Expr, angle: bool) -> Option<Expr> {
    let (base, conditions): (&Expr, Vec<Expr>) = match item {
        Expr::Call { name, args } if name == WHEN => (args.first()?, args[1..].to_vec()),
        other => (other, Vec::new()),
    };
    let periodic = parameter(&conditions);
    let base = match base {
        Expr::Equation { lhs, rhs } => {
            let value = degree_value(rhs)?;
            let marked = match periodic {
                // Perioden må være et brøktall; ellers er ikke den ukjente et gradtall.
                Some(k) => {
                    let (_, period) = periodic_parts(&value, k)?;
                    value.free_symbols().len() == 1
                        && convert::from_expr(&period).ok()?.as_num().is_some()
                }
                None => angle && value.free_symbols().is_empty(),
            };
            if !marked {
                return None;
            }
            Expr::equation((**lhs).clone(), value)
        }
        Expr::Relation { op, lhs, rhs } if angle => {
            Expr::relation(*op, degree_value(lhs)?, degree_value(rhs)?)
        }
        Expr::Binary { op: BinaryOp::And, lhs, rhs } if angle => {
            let side = |e: &Expr| match e {
                Expr::Relation { op, lhs, rhs } => {
                    Some(Expr::relation(*op, degree_value(lhs)?, degree_value(rhs)?))
                }
                _ => None,
            };
            Expr::binary(BinaryOp::And, side(lhs)?, side(rhs)?)
        }
        _ => return None,
    };
    let mut args = vec![base];
    args.extend(conditions);
    args.push(Expr::call(DEGREES, Vec::new()));
    Some(Expr::call(WHEN, args))
}

/// Svaret på en likning i gradmodus, merket så det vises med gradtegn. `question` er kommandoen
/// slik den ble stilt, `answer` motorens svar på radianform. `None` når svaret ikke er vinkler;
/// da skal det behandles som andre svar.
pub fn degree_solutions(question: &Expr, answer: &Expr) -> Option<Expr> {
    let question = question.assigned_value().unwrap_or(question);
    let Expr::Call { name, args } = question else { return None };
    if !matches!(name.to_lowercase().as_str(), "løs" | "los" | "solve" | "nløs" | "nlos" | "nsolve")
    {
        return None;
    }
    let (main, options) = Expr::call_groups("", args);
    let first = main.first()?;
    let var = match options {
        Some([Expr::Symbol(s)]) => s.clone(),
        _ => solve::default_variable(&first.free_symbols()).ok()?,
    };
    let angle = has_call(first, &TRIG) && only_angle(first, &var);
    let list = |v: &Expr| match v {
        Expr::List(items) if !items.is_empty() => {
            items.iter().map(|i| degree_item(i, angle)).collect::<Option<_>>().map(Expr::List)
        }
        _ => None,
    };
    match answer {
        Expr::Assign { name, params, pieces } => Some(Expr::Assign {
            name: name.clone(),
            params: params.clone(),
            pieces: pieces
                .iter()
                .map(|p| Some(Piece::new(list(&p.value)?, p.condition.clone())))
                .collect::<Option<_>>()?,
        }),
        other => list(other),
    }
}

/// `asin(c)` o.l. lest som grader, som desimaltall.
fn inverses_in_degrees(e: &Expr) -> Result<Expr> {
    Ok(match e {
        Expr::Call { name, .. } if INVERSE.contains(&name.as_str()) => {
            let radians = eval_f64(e, &EmptyEnv)?;
            numeric::decimal_expr(radians.to_degrees(), 15)?
        }
        other => other.try_map_children(inverses_in_degrees)?,
    })
}

fn has_degree_marker(e: &Expr) -> bool {
    matches!(e, Expr::Call { name, .. } if name == DEGREES)
        || e.children().into_iter().any(has_degree_marker)
}

/// Desimalformen av et svar fra [`degree_solutions`]. `None` for svar uten gradmerke.
pub fn degree_decimal(read: &Expr, digits: u8) -> Option<Result<Expr>> {
    has_degree_marker(read)
        .then(|| inverses_in_degrees(read).and_then(|e| crate::numeric(&e, digits)))
}

// Visning.

/// Leddene i en sum med fortegn.
pub fn signed_terms(e: &Expr) -> Vec<(bool, Expr)> {
    fn walk(e: &Expr, negative: bool, out: &mut Vec<(bool, Expr)>) {
        match e {
            Expr::Binary { op: BinaryOp::Add, lhs, rhs } => {
                walk(lhs, negative, out);
                walk(rhs, negative, out);
            }
            Expr::Binary { op: BinaryOp::Sub, lhs, rhs } => {
                walk(lhs, negative, out);
                walk(rhs, !negative, out);
            }
            Expr::Unary { op: UnaryOp::Neg, expr } => walk(expr, !negative, out),
            other => out.push((negative, other.clone())),
        }
    }
    let mut out = Vec::new();
    walk(e, false, &mut out);
    out
}

/// `c` når `e` er `c·k` (`None` inni: faktoren er 1).
fn coefficient(e: &Expr, k: &str) -> Option<Option<Expr>> {
    let free = |x: &Expr| !x.free_symbols().contains(k);
    match e {
        Expr::Symbol(s) if s == k => Some(None),
        Expr::Binary { op: BinaryOp::Mul, lhs, rhs } if free(lhs) => {
            Some(Some(match coefficient(rhs, k)? {
                None => (**lhs).clone(),
                Some(c) => Expr::binary(BinaryOp::Mul, (**lhs).clone(), c),
            }))
        }
        Expr::Binary { op: BinaryOp::Mul, lhs, rhs } if free(rhs) => {
            Some(Some(match coefficient(lhs, k)? {
                None => (**rhs).clone(),
                Some(c) => Expr::binary(BinaryOp::Mul, c, (**rhs).clone()),
            }))
        }
        Expr::Binary { op: BinaryOp::Div, lhs, rhs } if free(rhs) => {
            let c = coefficient(lhs, k)?.unwrap_or_else(|| Expr::int(1));
            Some(Some(Expr::binary(BinaryOp::Div, c, (**rhs).clone())))
        }
        _ => None,
    }
}

/// Deler en periodisk verdi i leddene uten parameteren og perioden (positiv skrivemåte; `k`
/// løper over alle hele tall, så fortegnet har ingen betydning).
pub fn periodic_parts(value: &Expr, k: &str) -> Option<(Vec<(bool, Expr)>, Expr)> {
    let mut offsets = Vec::new();
    let mut period = None;
    for (negative, term) in signed_terms(value) {
        if term.free_symbols().contains(k) {
            if period.is_some() {
                return None;
            }
            let mut c = coefficient(&term, k)?.unwrap_or_else(|| Expr::int(1));
            while let Expr::Unary { op: UnaryOp::Neg, expr } = c {
                c = *expr;
            }
            period = Some(c);
        } else {
            offsets.push((negative, term));
        }
    }
    Some((offsets, period?))
}

fn atom(e: &Expr) -> bool {
    matches!(e, Expr::Number(_) | Expr::Symbol(_) | Expr::Constant(_) | Expr::Call { .. })
}

fn plain(e: &Expr, latex: bool) -> String {
    if latex { to_latex(e) } else { to_text(e) }
}

/// Et ledd som vinkel. Et ledd med `asin` o.l. er allerede en vinkel og får ikke gradtegn.
fn angle_term(e: &Expr, degrees: bool, latex: bool) -> String {
    let written = plain(e, latex);
    let wrapped = || match (atom(e), latex) {
        (true, _) => written.clone(),
        (false, true) => skolecas_expr::fenced("(", ")", &written),
        (false, false) => format!("({written})"),
    };
    if !degrees || has_call(e, &INVERSE) {
        return match e {
            Expr::Binary { op: BinaryOp::Add | BinaryOp::Sub, .. } => wrapped(),
            _ => written,
        };
    }
    let inner = if atom(e) { written.clone() } else { wrapped() };
    if latex { format!(r"{inner}^{{\circ}}") } else { format!("{inner}°") }
}

fn sum(terms: &[(bool, Expr)], degrees: bool, latex: bool) -> String {
    let mut out = String::new();
    for (i, (negative, t)) in terms.iter().enumerate() {
        match (i, negative) {
            (0, true) => out.push('-'),
            (0, false) => {}
            (_, true) => out.push_str(" - "),
            (_, false) => out.push_str(" + "),
        }
        out.push_str(&angle_term(t, degrees, latex));
    }
    out
}

/// Perioden i radianer skrevet kort: `2π`, `π/2`.
fn period(e: &Expr, degrees: bool, latex: bool) -> String {
    if !degrees
        && let Some(r) = convert::from_expr(e)
            .ok()
            .and_then(|n| simplify(&n).ok())
            .and_then(|n| node::pi_multiple(&n))
    {
        let one = num_bigint::BigInt::from(1);
        let top = if *r.numer() == one { String::new() } else { r.numer().to_string() };
        let pi = if latex { format!(r"{top}\pi") } else { format!("{top}π") };
        return match (*r.denom() == one, latex) {
            (true, _) => pi,
            (false, true) => format!(r"\frac{{{pi}}}{{{}}}", r.denom()),
            (false, false) => format!("{pi}/{}", r.denom()),
        };
    }
    angle_term(e, degrees, latex)
}

fn value(e: &Expr, k: Option<&str>, degrees: bool, latex: bool) -> String {
    // Et punkt `(π/2 + k·2π, 1)`: hver koordinat skrives for seg.
    if let Expr::Tuple(items) = e
        && k.is_some()
    {
        let parts: Vec<String> = items.iter().map(|i| value(i, k, degrees, latex)).collect();
        return if latex {
            skolecas_expr::fenced("(", ")", &parts.join(", "))
        } else {
            format!("({})", parts.join(", "))
        };
    }
    if let Some(k) = k
        && let Some((offsets, p)) = periodic_parts(e, k)
    {
        let times = if latex { r" \cdot " } else { "·" };
        let step = format!("{k}{times}{}", period(&p, degrees, latex));
        return if offsets.is_empty() {
            step
        } else {
            format!("{} + {step}", sum(&offsets, degrees, latex))
        };
    }
    if degrees { sum(&signed_terms(e), true, latex) } else { plain(e, latex) }
}

fn relation_symbol(op: skolecas_expr::RelOp, latex: bool) -> &'static str {
    let (text, tex) = crate::condition::symbol_for(op);
    if latex { tex } else { text }
}

fn line(base: &Expr, k: Option<&str>, degrees: bool, latex: bool) -> String {
    let side = |e: &Expr| match e {
        Expr::Symbol(_) => plain(e, latex),
        other => value(other, k, degrees, latex),
    };
    match base {
        Expr::Equation { lhs, rhs } => {
            format!("{} = {}", plain(lhs, latex), value(rhs, k, degrees, latex))
        }
        Expr::Relation { op, lhs, rhs } => {
            format!("{} {} {}", side(lhs), relation_symbol(*op, latex), side(rhs))
        }
        Expr::Binary { op: BinaryOp::And, lhs, rhs } => match (&**lhs, &**rhs) {
            (
                Expr::Relation { op: a, lhs: low, rhs: x },
                Expr::Relation { op: b, lhs: y, rhs: high },
            ) if x == y => format!(
                "{} {} {} {} {}",
                side(low),
                relation_symbol(*a, latex),
                side(x),
                relation_symbol(*b, latex),
                side(high)
            ),
            _ => plain(base, latex),
        },
        Expr::List(items) => {
            let items: Vec<String> = items.iter().map(|i| line(i, k, degrees, latex)).collect();
            if latex {
                skolecas_expr::fenced(r"\{", r"\}", &items.join(", "))
            } else {
                format!("{{{}}}", items.join(", "))
            }
        }
        other => value(other, k, degrees, latex),
    }
}

/// Visningen av en merket løsning uten heltallsmerket til slutt: teksten og parameteren.
pub(crate) fn marked<'a>(
    base: &'a Expr,
    conditions: &'a [Expr],
    latex: bool,
) -> (String, Option<&'a str>) {
    let k = parameter(conditions);
    let degrees =
        conditions.iter().any(|c| matches!(c, Expr::Call { name, .. } if name == DEGREES));
    (line(base, k, degrees, latex), k)
}

/// «(k ∈ ℤ)» etter svaret, med grenser på `k` i samme parentes: «(k ∈ ℤ, k ≥ 0)».
pub(crate) fn integer_note(k: &str, limits: &[String], latex: bool) -> String {
    let more: String = limits.iter().map(|l| format!(", {l}")).collect();
    if latex {
        format!(
            r" \quad {}",
            skolecas_expr::fenced("(", ")", &format!(r"{k} \in \mathbb{{Z}}{more}"))
        )
    } else {
        format!(" ({k} ∈ ℤ{more})")
    }
}
