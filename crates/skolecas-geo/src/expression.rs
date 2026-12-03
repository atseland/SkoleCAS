//! Uttrykk som viser til objekter: validering, avhengigheter og evaluering.
//!
//! All utregning går gjennom [`skolecas_expr::eval_f64`]; her ligger bare oppslagene. Måle­funksjonene
//! (`x(A)`, `Distance(A, B)` …) er [`Env::call_expr`]-kroker, så de virker overalt der et uttrykk
//! regnes ut med [`GeoEnv`].

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::BTreeSet;

use skolecas_expr::{
    BinaryOp, BindVar, Env, EvalError, Expr, UnaryOp, eval_f64, is_builtin_function,
};

use crate::compute::measure;
use crate::construction::State;
use crate::symbolic::{self, StateLookup};
// --- probability ---
use crate::distributions;
// --- /probability ---
// --- lists ---
use crate::{lists, vectors};
// --- /lists ---
use crate::{GeoError, GeoValue, ObjectId, ObjectKind, Vec2};

/// Koordinatnavnene; de er bundet i likninger og ulikheter og blir aldri glidere.
pub(crate) const COORDINATES: [&str; 3] = ["x", "y", "z"];

/// Navnene på kommandoen for parameterkurver.
pub(crate) const CURVE: [&str; 2] = ["Kurve", "Curve"];

/// Navnene på kommandoene for tekst i grafikkfeltet; den siste gir LaTeX.
pub(crate) const TEXT: [&str; 3] = ["Tekst", "Text", "LaTeX"];

/// Dypeste kjede av brukerfunksjoner under evaluering.
const MAX_DEPTH: u32 = 64;
/// Flest funksjonskall i én utregning; en kjede av funksjoner kan ellers vokse eksponentielt.
const MAX_CALLS: u32 = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hook {
    X,
    Y,
    // --- 3d ---
    Z,
    Volume,
    SurfaceArea,
    Distance,
    Angle,
    Area,
    Slope,
    Length,
    Radius,
    Perimeter,
    // --- lists --- vektorer.
    Dot,
    IsParallel,
    IsPerpendicular,
}

const HOOKS: &[(&str, Hook)] = &[
    ("x", Hook::X),
    ("y", Hook::Y),
    ("Distance", Hook::Distance),
    ("Avstand", Hook::Distance),
    ("Angle", Hook::Angle),
    ("Vinkel", Hook::Angle),
    ("Area", Hook::Area),
    ("Areal", Hook::Area),
    ("Slope", Hook::Slope),
    ("Stigning", Hook::Slope),
    ("Length", Hook::Length),
    ("Lengde", Hook::Length),
    ("Radius", Hook::Radius),
    ("Perimeter", Hook::Perimeter),
    ("Omkrets", Hook::Perimeter),
    // --- 3d ---
    ("z", Hook::Z),
    ("Volume", Hook::Volume),
    ("Volum", Hook::Volume),
    ("SurfaceArea", Hook::SurfaceArea),
    ("Overflate", Hook::SurfaceArea),
    // --- lists ---
    ("Skalarprodukt", Hook::Dot),
    ("ScalarProduct", Hook::Dot),
    ("ErParallell", Hook::IsParallel),
    ("IsParallel", Hook::IsParallel),
    ("ErVinkelrett", Hook::IsPerpendicular),
    ("IsPerpendicular", Hook::IsPerpendicular),
];

// --- lists ---
/// Er uttrykket et ja/nei-spørsmål (`ErParallell(u, v)`)? Verdien er 1 eller 0.
fn is_predicate(expr: &Expr) -> bool {
    let Expr::Call { name, .. } = expr else { return false };
    matches!(hook(name), Some(Hook::IsParallel | Hook::IsPerpendicular))
}

impl crate::GeoObject {
    /// Er verdien et ja/nei-svar (1 eller 0)?
    pub fn is_predicate(&self) -> bool {
        self.definition.expr().is_some_and(is_predicate)
    }
}

/// Retningen til en vektor, en rett kurve eller et punkt (stedsvektoren).
fn direction(value: &GeoValue) -> Option<Vec2> {
    match value {
        GeoValue::Point(p) => Some(*p),
        GeoValue::Vector { start, end } => Some(*end - *start),
        other => other.as_linear().map(|l| l.dir),
    }
}

/// Skalarprodukt, vinkel og parallell/vinkelrett mellom to retninger.
fn between(hook: Hook, a: Vec2, b: Vec2) -> Option<f64> {
    let (dot, cross) = (a.dot(b), a.x * b.y - a.y * b.x);
    if hook == Hook::Dot {
        return Some(dot);
    }
    let size = a.x.hypot(a.y) * b.x.hypot(b.y);
    if size == 0.0 {
        return None;
    }
    let yes = |v: bool| f64::from(u8::from(v));
    Some(match hook {
        Hook::IsParallel => yes(cross.abs() <= 1e-9 * size),
        Hook::IsPerpendicular => yes(dot.abs() <= 1e-9 * size),
        _ => cross.abs().atan2(dot),
    })
}
// --- /lists ---

fn hook(name: &str) -> Option<Hook> {
    HOOKS.iter().find(|(n, _)| *n == name).map(|(_, h)| *h)
}

pub(crate) fn is_hook(name: &str) -> bool {
    hook(name).is_some()
}

pub(crate) fn hook_names() -> impl Iterator<Item = &'static str> {
    HOOKS.iter().map(|(n, _)| *n)
}

impl Hook {
    fn accepts(self, kinds: &[ObjectKind]) -> bool {
        use ObjectKind as K;
        // --- 3d ---
        if crate::space::involves_space(self, kinds) {
            return crate::space::accepts(self, kinds);
        }
        match (self, kinds) {
            (Hook::X | Hook::Y | Hook::Z, [k]) => matches!(k, K::Point | K::Vector),
            (Hook::Distance, [a, b]) => {
                (*a == K::Point && (*b == K::Point || b.is_straight()))
                    || (*b == K::Point && a.is_straight())
            }
            (Hook::Angle, [a, b, c]) => [a, b, c].iter().all(|k| **k == K::Point),
            // --- lists ---
            (Hook::Angle | Hook::Dot, [a, b]) => {
                [a, b].iter().all(|k| matches!(k, K::Point | K::Vector))
            }
            (Hook::IsParallel | Hook::IsPerpendicular, [a, b]) => {
                [a, b].iter().all(|k| k.has_direction() || **k == K::Point)
            }
            // --- conic ---
            (Hook::Area | Hook::Radius, [K::Conic]) => true,
            // --- dynamics ---
            (Hook::Area | Hook::Perimeter | Hook::Radius, [K::Sector]) => true,
            (Hook::Length | Hook::Perimeter | Hook::Radius, [K::Arc]) => true,
            (Hook::Area | Hook::Perimeter, [k]) => matches!(k, K::Polygon | K::Circle),
            (Hook::Slope, [k]) => k.has_direction(),
            (Hook::Length, [k]) => matches!(k, K::Segment | K::Vector),
            (Hook::Radius, [k]) => *k == K::Circle,
            _ => false,
        }
    }

    fn apply(self, v: &[&GeoValue]) -> Option<f64> {
        // --- 3d ---
        let space = matches!(self, Hook::Volume | Hook::SurfaceArea)
            || v.iter().any(|v| matches!(v, GeoValue::Space(_)));
        if space {
            return crate::space::apply(self, v);
        }
        match (self, v) {
            (Hook::Z, [GeoValue::Point(_) | GeoValue::Vector { .. }]) => Some(0.0),
            (Hook::X, [GeoValue::Point(p)]) => Some(p.x),
            (Hook::Y, [GeoValue::Point(p)]) => Some(p.y),
            (Hook::X, [GeoValue::Vector { start, end }]) => Some(end.x - start.x),
            (Hook::Y, [GeoValue::Vector { start, end }]) => Some(end.y - start.y),
            (Hook::Distance, [a, b]) => measure::distance(a, b),
            // --- lists ---
            (Hook::Angle | Hook::Dot | Hook::IsParallel | Hook::IsPerpendicular, [a, b]) => {
                between(self, direction(a)?, direction(b)?)
            }
            (Hook::Angle, [a, b, c]) => {
                measure::angle(a.as_point()?, b.as_point()?, c.as_point()?).map(|a| a.radians)
            }
            (Hook::Area, [a]) => measure::area(a),
            (Hook::Perimeter, [a]) => measure::perimeter(a),
            (Hook::Slope, [a]) => measure::slope(a),
            (Hook::Length, [a]) => measure::length(a),
            // --- conic ---
            (Hook::Radius, [GeoValue::Conic(c)]) => c.radius(),
            // --- dynamics ---
            (Hook::Radius, [GeoValue::Arc(a)]) => Some(a.radius),
            (Hook::Radius, [a]) => a.as_circle().map(|c| c.1),
            _ => None,
        }
    }
}

/// Delene av `Kurve(x(t), y(t), t, fra, til)`.
pub(crate) struct CurveParts<'a> {
    pub x: &'a Expr,
    pub y: &'a Expr,
    pub param: &'a str,
    pub from: &'a Expr,
    pub to: &'a Expr,
}

pub(crate) fn curve_parts(expr: &Expr) -> Option<CurveParts<'_>> {
    let Expr::Call { name, args } = expr else { return None };
    if !CURVE.contains(&name.as_str()) {
        return None;
    }
    match args.as_slice() {
        [x, y, Expr::Symbol(param), from, to] => Some(CurveParts { x, y, param, from, to }),
        _ => None,
    }
}

/// Delene av `Tekst("…", posisjon)` eller `Tekst("…", posisjon, 1)` for LaTeX.
pub(crate) struct TextParts<'a> {
    pub text: &'a str,
    pub at: &'a Expr,
    pub latex: bool,
}

pub(crate) fn text_parts(expr: &Expr) -> Option<TextParts<'_>> {
    let expr = match expr {
        Expr::Assign { params: None, value, .. } => value,
        other => other,
    };
    let Expr::Call { name, args } = expr else { return None };
    if !TEXT.contains(&name.as_str()) {
        return None;
    }
    let (text, at, flag) = match args.as_slice() {
        [Expr::Text(text), at] => (text, at, None),
        [Expr::Text(text), at, Expr::Number(flag)] => (text, at, Some(flag.to_f64())),
        _ => return None,
    };
    let latex = flag.map_or(name == "LaTeX", |f| f != 0.0);
    Some(TextParts { text, at, latex })
}

/// Sammenligning eller en logisk sammensetning av sammenligninger.
fn is_condition(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Relation { .. }
            | Expr::Binary { op: BinaryOp::And | BinaryOp::Or, .. }
            | Expr::Unary { op: UnaryOp::Not, .. }
    )
}

pub(crate) fn uses_coordinates(expr: &Expr) -> bool {
    let symbols = expr.free_symbols();
    symbols.contains("x") || symbols.contains("y")
}

/// Likning eller ulikhet i `x` og `y`.
pub(crate) fn is_region(expr: &Expr) -> bool {
    matches!(expr, Expr::Equation { .. }) || (is_condition(expr) && uses_coordinates(expr))
}

fn coordinate_names() -> Vec<String> {
    vec!["x".to_owned(), "y".to_owned()]
}

/// Likningen `y = g(x)` eller `g(x) = y`: høyresiden `g`.
pub(crate) fn explicit_graph(expr: &Expr) -> Option<&Expr> {
    let Expr::Equation { lhs, rhs } = expr else { return None };
    [(lhs, rhs), (rhs, lhs)].into_iter().find_map(|(side, other)| match &**side {
        Expr::Symbol(s) if s == "y" && !other.free_symbols().contains("y") => Some(&**other),
        _ => None,
    })
}

/// Polynomgraden i `x` og `y` så langt den kan ses av oppbygningen; `None` når den ikke kan det.
fn degree(expr: &Expr) -> Option<u32> {
    let constant = |e: &Expr| degree(e) == Some(0);
    Some(match expr {
        Expr::Number(_) | Expr::Constant(_) => 0,
        Expr::Symbol(s) => u32::from(s == "x" || s == "y"),
        Expr::Unary { op: UnaryOp::Neg, expr } => degree(expr)?,
        Expr::Unary { expr, .. } if constant(expr) => 0,
        Expr::Binary { op, lhs, rhs } => match op {
            BinaryOp::Add | BinaryOp::Sub => degree(lhs)?.max(degree(rhs)?),
            BinaryOp::Mul => degree(lhs)?.saturating_add(degree(rhs)?),
            BinaryOp::Div if constant(rhs) => degree(lhs)?,
            BinaryOp::Pow if constant(lhs) && constant(rhs) => 0,
            BinaryOp::Pow if matches!(&**rhs, Expr::Number(n) if n.to_f64() == 1.0) => degree(lhs)?,
            _ => return None,
        },
        Expr::Call { args, .. } if args.iter().all(constant) => 0,
        _ => return None,
    })
}

/// Er likningen en rett linje, uansett hvilke verdier parametrene får?
pub(crate) fn is_linear_equation(expr: &Expr) -> bool {
    let Expr::Equation { lhs, rhs } = expr else { return false };
    degree(lhs).is_some_and(|d| d <= 1) && degree(rhs).is_some_and(|d| d <= 1)
}

/// Koeffisientene `[a, b, c]` i `a·x + b·y + c` for et uttrykk av grad høyst én. De regnes ut
/// ledd for ledd, så store konstantledd ikke spiser presisjonen i stigningen.
pub(crate) fn linear_coefficients(expr: &Expr, env: &dyn Env) -> Option<[f64; 3]> {
    if degree(expr)? == 0 {
        return Some([0.0, 0.0, eval_f64(expr, env).ok()?]);
    }
    let go = |e: &Expr| linear_coefficients(e, env);
    Some(match expr {
        Expr::Symbol(s) if s == "x" => [1.0, 0.0, 0.0],
        Expr::Symbol(_) => [0.0, 1.0, 0.0],
        Expr::Unary { op: UnaryOp::Neg, expr } => go(expr)?.map(|v| -v),
        Expr::Binary { op, lhs, rhs } => {
            let (a, b) = (go(lhs)?, go(rhs)?);
            match op {
                BinaryOp::Add => [a[0] + b[0], a[1] + b[1], a[2] + b[2]],
                BinaryOp::Sub => [a[0] - b[0], a[1] - b[1], a[2] - b[2]],
                // Én av faktorene er konstant, siden graden er høyst én.
                BinaryOp::Mul if degree(lhs)? == 0 => b.map(|v| v * a[2]),
                BinaryOp::Mul => a.map(|v| v * b[2]),
                BinaryOp::Div => a.map(|v| v / b[2]),
                BinaryOp::Pow => a,
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// Resultatet av å validere et uttrykk mot konstruksjonen.
pub(crate) struct Checked {
    pub kind: ObjectKind,
    pub parents: Vec<ObjectId>,
}

pub(crate) fn invalid(message: &str) -> GeoError {
    GeoError::InvalidExpression(message.to_owned())
}

/// Valider et frittstående uttrykk (et objekts definisjon).
pub(crate) fn check(state: &State, expr: &Expr) -> Result<Checked, GeoError> {
    if symbolic::contains(expr, &StateLookup(state)) {
        return symbolic::check(state, expr);
    }
    // --- 3d ---
    if let Some(checked) = crate::space::check(state, expr) {
        return checked;
    }
    // --- lists ---
    if let Some(checked) = lists::check(state, expr).or_else(|| vectors::check(state, expr)) {
        return checked;
    }
    // --- /lists ---
    let mut parents = BTreeSet::new();
    let p = &mut parents;
    let kind = match expr {
        Expr::Assign { params: Some(params), value, .. } => {
            let distinct = params.iter().enumerate().all(|(i, p)| !params[..i].contains(p));
            if params.is_empty() || !distinct {
                return Err(invalid("en funksjon trenger ulike variabler"));
            }
            walk(state, value, params, p)?;
            ObjectKind::Function
        }
        Expr::Tuple(items) if items.len() == 2 => {
            for item in items {
                walk(state, item, &[], p)?;
            }
            ObjectKind::Point
        }
        Expr::Text(text) => {
            // --- dynamics --- verdiene teksten viser, er foreldre.
            crate::text::parents(state, text, p);
            ObjectKind::Text
        }
        e if text_parts(e).is_some() => {
            let parts = text_parts(e).ok_or(invalid("ugyldig tekst"))?;
            // --- dynamics ---
            crate::text::parents(state, parts.text, p);
            match parts.at {
                Expr::Tuple(items) if items.len() == 2 => {
                    for item in items {
                        walk(state, item, &[], p)?;
                    }
                }
                Expr::Symbol(name) if state.by_name(name)?.kind == ObjectKind::Point => {
                    p.insert(state.by_name(name)?.id);
                }
                _ => return Err(invalid("teksten må plasseres i et punkt")),
            }
            ObjectKind::Text
        }
        Expr::Call { name, .. } if TEXT.contains(&name.as_str()) => {
            return Err(invalid("skriv Tekst(\"…\", (x, y))"));
        }
        Expr::Equation { lhs, rhs } => {
            if !uses_coordinates(expr) {
                return Err(invalid("en likning må inneholde x eller y"));
            }
            let bound = coordinate_names();
            walk(state, lhs, &bound, p)?;
            walk(state, rhs, &bound, p)?;
            if is_linear_equation(expr) {
                ObjectKind::Line
            // --- conic ---
            } else if crate::conic::is_conic_equation(expr) {
                ObjectKind::Conic
            } else {
                ObjectKind::Equation
            }
        }
        e if is_region(e) => {
            walk(state, e, &coordinate_names(), p)?;
            ObjectKind::Inequality
        }
        // --- ode ---
        e if crate::ode::is_call(e) => return crate::ode::check(state, e),
        e if curve_parts(e).is_some() => {
            let curve = curve_parts(e).ok_or(invalid("ugyldig kurve"))?;
            let bound = [curve.param.to_owned()];
            walk(state, curve.x, &bound, p)?;
            walk(state, curve.y, &bound, p)?;
            walk(state, curve.from, &[], p)?;
            walk(state, curve.to, &[], p)?;
            ObjectKind::Curve
        }
        Expr::Call { name, .. } if CURVE.contains(&name.as_str()) => {
            return Err(invalid("skriv Kurve(x(t), y(t), t, fra, til)"));
        }
        other => {
            walk(state, other, &[], p)?;
            match other {
                Expr::Unary { op: UnaryOp::Degree, .. } => ObjectKind::Angle,
                // --- lists --- vinkelen mellom to vektorer.
                Expr::Call { name, args } if hook(name) == Some(Hook::Angle) && args.len() == 2 => {
                    ObjectKind::Angle
                }
                _ => ObjectKind::Number,
            }
        }
    };
    Ok(Checked { kind, parents: parents.into_iter().collect() })
}

/// Valider et uttrykk som må gi et tall.
pub(crate) fn check_numeric(state: &State, expr: &Expr) -> Result<Checked, GeoError> {
    let mut parents = BTreeSet::new();
    walk(state, expr, &[], &mut parents)?;
    Ok(Checked { kind: ObjectKind::Number, parents: parents.into_iter().collect() })
}

pub(crate) fn walk(
    state: &State,
    expr: &Expr,
    bound: &[String],
    parents: &mut BTreeSet<ObjectId>,
) -> Result<(), GeoError> {
    // --- lists --- vektorregning og listekommandoer.
    if bound.is_empty()
        && let Some(lowered) = vectors::as_number(state, expr)
    {
        return walk(state, &lowered?, bound, parents);
    }
    if let Expr::Call { name, args } = expr
        && lists::check_number_call(state, name, args, parents)?
    {
        return Ok(());
    }
    // --- /lists ---
    // --- vilkår --- en likhet kan stå som vilkår i `If` og i logiske uttrykk.
    let conditions: Vec<(&Expr, bool)> = match expr {
        Expr::Call { name, args } if name == "If" => {
            args.iter().enumerate().map(|(i, a)| (a, i % 2 == 0 && i + 1 < args.len())).collect()
        }
        Expr::Binary { op: BinaryOp::And | BinaryOp::Or, lhs, rhs } => {
            vec![(&**lhs, true), (&**rhs, true)]
        }
        Expr::Unary { op: UnaryOp::Not, expr } => vec![(&**expr, true)],
        _ => Vec::new(),
    };
    if !conditions.is_empty() {
        for (part, is_test) in conditions {
            match part {
                Expr::Equation { lhs, rhs } if is_test => {
                    walk(state, lhs, bound, parents)?;
                    walk(state, rhs, bound, parents)?;
                }
                other => walk(state, other, bound, parents)?,
            }
        }
        return Ok(());
    }
    // --- /vilkår ---
    match expr {
        Expr::Number(_) | Expr::Constant(_) => {}
        Expr::Unary { expr, .. } => walk(state, expr, bound, parents)?,
        Expr::Binary { lhs, rhs, .. } | Expr::Relation { lhs, rhs, .. } => {
            walk(state, lhs, bound, parents)?;
            walk(state, rhs, bound, parents)?;
        }
        Expr::Symbol(name) => {
            // En celle i regnearket er ingen forelder; se [`crate::sheet`].
            if !bound.contains(name) && !crate::sheet::refers_to_cell(state, name) {
                let object = state.by_name(name)?;
                if !object.kind.is_numeric() {
                    return Err(GeoError::WrongType { name: name.clone(), found: object.kind });
                }
                parents.insert(object.id);
            }
        }
        Expr::Call { name, args } => {
            if let Some(h) = hook(name) {
                let mut kinds = Vec::new();
                for arg in args {
                    // --- nested --- `Volum(Kube(A, B))`.
                    if let Some(nested) = crate::space::check_nested(state, arg) {
                        let nested = nested?;
                        parents.extend(nested.parents);
                        kinds.push(nested.kind);
                        continue;
                    }
                    // --- inline --- `Avstand((0, 0), A)`; ikke inne i funksjoner, der
                    // argumentet ville blitt laget på nytt for hver `x`.
                    if bound.is_empty() && !matches!(arg, Expr::Symbol(_)) {
                        let written = crate::inline::check_argument(state, arg)?;
                        parents.extend(written.parents);
                        kinds.push(written.kind);
                        continue;
                    }
                    let Expr::Symbol(s) = arg else {
                        return Err(GeoError::InvalidExpression(format!(
                            "argumentene til «{name}» må være objektnavn"
                        )));
                    };
                    if bound.contains(s) {
                        return Err(GeoError::InvalidExpression(format!(
                            "«{name}» kan ikke brukes på funksjonsvariabelen «{s}»"
                        )));
                    }
                    let object = state.by_name(s)?;
                    parents.insert(object.id);
                    kinds.push(object.kind);
                }
                if !h.accepts(&kinds) {
                    return Err(GeoError::InvalidExpression(format!(
                        "«{name}» kan ikke brukes på disse objektene"
                    )));
                }
                return Ok(());
            }
            // --- probability ---
            if state.by_name(name).is_err() && distributions::is_call(name, args.len()) {
                for (position, arg) in args.iter().enumerate() {
                    // `sann` på plassen til `kumulativ` er ikke et objektnavn.
                    let flag = distributions::flag_argument(name, position, arg)
                        .is_some_and(|word| state.by_name(word).is_err());
                    if !flag {
                        walk(state, arg, bound, parents)?;
                    }
                }
                return Ok(());
            }
            if state.by_name(name).is_err() && skolecas_num::distribution_command(name).is_some() {
                return Err(GeoError::Arity(name.clone()));
            }
            // --- /probability ---
            if !is_builtin_function(name) {
                let object =
                    state.by_name(name).map_err(|_| GeoError::UnknownFunction(name.clone()))?;
                let arity = match object.definition.expr() {
                    Some(Expr::Assign { params: Some(p), .. }) => p.len(),
                    _ => {
                        return Err(GeoError::WrongType { name: name.clone(), found: object.kind });
                    }
                };
                if arity != args.len() {
                    return Err(GeoError::Arity(name.clone()));
                }
                parents.insert(object.id);
            }
            for a in args {
                walk(state, a, bound, parents)?;
            }
        }
        _ => return Err(invalid("uttrykket gir ikke et tall")),
    }
    Ok(())
}

/// Navnene uttrykket må finne blant objektene: symboler som ikke er bundet av en funksjon, en
/// kurve eller en likning.
pub(crate) fn free_names(expr: &Expr) -> BTreeSet<String> {
    // --- ode --- variablene i `f(x, y)` blir aldri glidere.
    if let Some(mut names) = crate::ode::free_names(expr) {
        distributions::flag_names().for_each(|flag| {
            names.remove(flag);
        });
        return names;
    }
    // --- 3d ---
    if let Some(names) = crate::space::free_names(expr) {
        return names;
    }
    let mut names = match curve_parts(expr) {
        Some(c) => {
            let mut inner = c.x.free_symbols();
            inner.append(&mut c.y.free_symbols());
            inner.remove(c.param);
            inner.append(&mut c.from.free_symbols());
            inner.append(&mut c.to.free_symbols());
            inner
        }
        None => expr.free_symbols(),
    };
    for coordinate in COORDINATES {
        names.remove(coordinate);
    }
    // --- probability ---
    // `sann` og `usann` skal aldri bli glidere.
    distributions::flag_names().for_each(|flag| {
        names.remove(flag);
    });
    // --- /probability ---
    names
}

/// Alle navn på brukerfunksjoner som kalles i uttrykket.
pub(crate) fn called_names(expr: &Expr, out: &mut BTreeSet<String>) {
    if let Expr::Call { name, .. } = expr
        && !is_builtin_function(name)
        && !is_hook(name)
        // --- probability ---
        && skolecas_num::distribution_command(name).is_none()
    // --- /probability ---
    {
        out.insert(name.clone());
    }
    for child in expr.children() {
        called_names(child, out);
    }
}

/// Gi nytt navn til alle henvisninger til et objekt. Bundne variabler røres ikke.
pub(crate) fn rename_references(
    expr: &mut Expr,
    old: &str,
    new: &str,
    bound: &[String],
) -> Result<(), GeoError> {
    let is_bound = |s: &str| bound.iter().any(|b| b == s);
    // --- 3d ---
    if let Some(done) = crate::space::rename(expr, old, new, bound) {
        return done;
    }
    match expr {
        // `f'` følger funksjonen `f`.
        Expr::Symbol(s) if s.trim_end_matches('\'') == old && s != old && !is_bound(old) => {
            *s = format!("{new}{}", &s[old.len()..]);
        }
        Expr::Symbol(s) if s == old && !is_bound(old) => {
            if is_bound(new) {
                return Err(GeoError::NameCaptured(new.to_owned()));
            }
            *s = new.to_owned();
        }
        Expr::Call { name, args } if CURVE.contains(&name.as_str()) && args.len() == 5 => {
            let mut inner = bound.to_vec();
            if let Expr::Symbol(param) = &args[2] {
                inner.push(param.clone());
            }
            let (curve, range) = args.split_at_mut(3);
            for a in &mut curve[..2] {
                rename_references(a, old, new, &inner)?;
            }
            for a in range {
                rename_references(a, old, new, bound)?;
            }
        }
        Expr::Call { name, args } => {
            if name.trim_end_matches('\'') == old {
                *name = format!("{new}{}", &name[old.len()..]);
            }
            for a in args {
                rename_references(a, old, new, bound)?;
            }
        }
        Expr::Unary { expr, .. } => rename_references(expr, old, new, bound)?,
        Expr::Binary { lhs, rhs, .. }
        | Expr::Relation { lhs, rhs, .. }
        | Expr::Equation { lhs, rhs } => {
            rename_references(lhs, old, new, bound)?;
            rename_references(rhs, old, new, bound)?;
        }
        Expr::Tuple(items) | Expr::List(items) => {
            for item in items {
                rename_references(item, old, new, bound)?;
            }
        }
        // --- dynamics --- verdiene en tekst viser.
        Expr::Text(text) => *text = crate::text::rename(text, old, new),
        Expr::Assign { params, value, .. } => {
            let params = params.clone().unwrap_or_default();
            rename_references(value, old, new, &params)?;
        }
        _ => {}
    }
    Ok(())
}

/// Konstruksjonen sett fra evaluatoren: tall, vinkler og linjestykkelengder som variabler,
/// brukerfunksjoner som kall og målefunksjoner (`x(A)`, `Area(poly1)`) på objekter.
pub struct GeoEnv<'a> {
    state: &'a State,
    depth: Cell<u32>,
    calls: Cell<u32>,
}

impl<'a> GeoEnv<'a> {
    pub(crate) fn new(state: &'a State) -> Self {
        GeoEnv { state, depth: Cell::new(0), calls: Cell::new(0) }
    }

    pub(crate) fn state(&self) -> &'a State {
        self.state
    }

    /// Verdien av et funksjonsobjekt. `None` hvis det ikke er en funksjon av så mange variabler.
    pub(crate) fn function(&self, id: ObjectId, args: &[f64]) -> Option<f64> {
        let object = self.state.objects.get(&id)?;
        let Some(Expr::Assign { params: Some(params), value, .. }) = object.effective_expr() else {
            return None;
        };
        if params.len() != args.len() {
            return None;
        }
        if !object.value.is_defined() {
            return Some(f64::NAN);
        }
        if self.depth.get() == 0 {
            self.calls.set(0);
        }
        if self.depth.get() >= MAX_DEPTH || self.calls.get() >= MAX_CALLS {
            return Some(f64::NAN);
        }
        self.depth.set(self.depth.get() + 1);
        self.calls.set(self.calls.get() + 1);
        let result = eval_bound(value, params, args, self);
        self.depth.set(self.depth.get() - 1);
        Some(result)
    }
}

impl Env for GeoEnv<'_> {
    fn var(&self, name: &str) -> Option<f64> {
        let Ok(object) = self.state.by_name(name) else {
            // --- probability ---
            let flag = distributions::flag_value(name);
            // --- sheet ---
            return flag.or_else(|| crate::sheet::cell_value(self.state, name));
        };
        let value = object.kind.is_numeric().then(|| object.value.as_number().unwrap_or(f64::NAN));
        // Vinkelobjekter lagres i radianer; i gradmodus er tallverdien i grader.
        match object.kind {
            ObjectKind::Angle if self.state.degrees => value.map(f64::to_degrees),
            _ => value,
        }
    }

    fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
        // --- probability ---
        let Ok(object) = self.state.by_name(name) else { return distributions::call(name, args) };
        // --- /probability ---
        self.function(object.id, args)
    }

    fn call_expr(&self, name: &str, args: &[Expr]) -> Option<Result<f64, EvalError>> {
        // --- lists ---
        if let Some(value) = lists::number_call(self.state, name, args) {
            return Some(Ok(value));
        }
        if matches!(name, "abs" | "Projeksjon" | "Projection" | "Enhetsvektor" | "UnitVector") {
            let call = Expr::call(name, args.to_vec());
            if vectors::is_operation(self.state, &call) {
                return Some(eval_f64(&vectors::scalar(self.state, &call), self));
            }
        }
        // --- /lists ---
        let hook = hook(name)?;
        let objects = args
            .iter()
            .map(|a| match a {
                Expr::Symbol(s) => {
                    self.state.by_name(s).ok().map(|o| (o.kind, Cow::Borrowed(&o.value)))
                }
                // --- nested --- // --- inline --- samme fordeling som i typesjekken.
                other => match other {
                    Expr::Call { name, args } if crate::space::claims(self.state, name, args) => {
                        crate::space::nested_value(self.state, other)
                    }
                    _ => crate::inline::argument_value(self.state, other),
                }
                .map(|(kind, value)| (kind, Cow::Owned(value))),
            })
            .collect::<Option<Vec<_>>>()?;
        let kinds: Vec<ObjectKind> = objects.iter().map(|(kind, _)| *kind).collect();
        if !hook.accepts(&kinds) {
            return None;
        }
        let values: Vec<&GeoValue> = objects.iter().map(|(_, v)| &**v).collect();
        let value = hook.apply(&values).unwrap_or(f64::NAN);
        let value =
            if hook == Hook::Angle && self.state.degrees { value.to_degrees() } else { value };
        Some(Ok(value))
    }

    fn degrees(&self) -> bool {
        self.state.degrees
    }
}

fn eval_bound(body: &Expr, params: &[String], args: &[f64], env: &dyn Env) -> f64 {
    match (params.split_first(), args.split_first()) {
        (Some((name, params)), Some((value, args))) => {
            eval_bound(body, params, args, &BindVar { name, value: *value, parent: env })
        }
        _ => eval_f64(body, env).unwrap_or(f64::NAN),
    }
}
