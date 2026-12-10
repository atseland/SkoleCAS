//! Uttrykk som viser til objekter: validering, avhengigheter og evaluering.
//!
//! All utregning går gjennom [`skolecas_expr::eval_f64`]; her ligger bare oppslagene. Måle­funksjonene
//! (`x(A)`, `Distance(A, B)` …) er [`Env::call_expr`]-kroker, så de virker overalt der et uttrykk
//! regnes ut med [`GeoEnv`].

use skolecas_expr::Message;
use skolecas_expr::msg;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};

use skolecas_expr::commands::{self, Op, Owner, TextOp};
use skolecas_expr::{
    BinaryOp, BindVar, Env, EvalError, Expr, UnaryOp, eval_f64, is_builtin_function,
};

use crate::compute::measure;
use crate::construction::State;
use crate::distributions;
use crate::engines::engines;
use crate::polynomial;
use crate::symbolic::{self, StateLookup};
use crate::{GeoError, GeoValue, ObjectId, ObjectKind, Vec2};

/// Koordinatnavnene; de er bundet i likninger og ulikheter og blir aldri glidere.
pub(crate) const COORDINATES: [&str; 3] = ["x", "y", "z"];

/// Er navnet kommandoen for parameterkurver?
pub(crate) fn is_curve(name: &str) -> bool {
    commands::find(Owner::Curve, name).is_some()
}

/// Kommandoen for tekst i grafikkfeltet med dette navnet.
fn text_command(name: &str) -> Option<TextOp> {
    match commands::find(Owner::Text, name)?.op {
        Op::Text(op) => Some(op),
        _ => None,
    }
}

/// Dypeste kjede av brukerfunksjoner under evaluering.
const MAX_DEPTH: u32 = 64;
/// Flest funksjonskall i én utregning; en kjede av funksjoner kan ellers vokse eksponentielt.
const MAX_CALLS: u32 = 20_000;
/// Flest kallverdier ett miljø husker før hukommelsen tømmes.
const MAX_KNOWN: usize = 1 << 16;
/// Flest argumenter i et kall som huskes.
const MAX_KEY_ARGS: usize = 4;

/// Funksjonen, antall argumenter og argumentene som bitmønstre (så `-0` og `0` er ulike).
type Key = (ObjectId, usize, [u64; MAX_KEY_ARGS]);

pub(crate) use skolecas_expr::commands::MeasureOp as Hook;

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

fn hook(name: &str) -> Option<Hook> {
    match commands::find(Owner::Measure, name)?.op {
        Op::Measure(hook) => Some(hook),
        _ => None,
    }
}

pub(crate) fn is_hook(name: &str) -> bool {
    hook(name).is_some() || crate::paths::is_value_command(name)
}

/// Typesjekken og utregningen av en målefunksjon.
trait Measurement {
    fn accepts(self, kinds: &[ObjectKind]) -> bool;
    fn apply(self, values: &[&GeoValue]) -> Option<f64>;
}

impl Measurement for Hook {
    fn accepts(self, kinds: &[ObjectKind]) -> bool {
        use ObjectKind as K;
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
            (Hook::Angle | Hook::Dot, [a, b]) => {
                [a, b].iter().all(|k| matches!(k, K::Point | K::Vector))
            }
            (Hook::IsParallel | Hook::IsPerpendicular, [a, b]) => {
                [a, b].iter().all(|k| k.has_direction() || **k == K::Point)
            }
            (Hook::Area | Hook::Radius, [K::Conic]) => true,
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
            (Hook::Radius, [GeoValue::Conic(c)]) => c.radius(),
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
    if !is_curve(name) {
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
        Expr::Assign { params: None, .. } => expr.assigned_value()?,
        other => other,
    };
    let Expr::Call { name, args } = expr else { return None };
    let command = text_command(name)?;
    let (text, at, flag) = match args.as_slice() {
        [Expr::Text(text), at] => (text, at, None),
        [Expr::Text(text), at, Expr::Number(flag)] => (text, at, Some(flag.to_f64())),
        _ => return None,
    };
    let latex = flag.map_or(command == TextOp::Latex, |f| f != 0.0);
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

/// Brukes en av koordinatene `x`, `y` eller `z`?
pub(crate) fn mentions_coordinate(expr: &Expr) -> bool {
    COORDINATES.iter().any(|c| expr.mentions(c))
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

/// Er likningen en rett linje, uansett hvilke verdier parametrene får?
pub(crate) fn is_linear_equation(expr: &Expr) -> bool {
    let Expr::Equation { lhs, rhs } = expr else { return false };
    polynomial::is_linear(lhs, rhs, &polynomial::LINE)
}

/// Resultatet av å validere et uttrykk mot konstruksjonen.
pub(crate) struct Checked {
    pub kind: ObjectKind,
    pub parents: Vec<ObjectId>,
}

pub(crate) fn invalid(message: Message) -> GeoError {
    GeoError::InvalidExpression(message)
}

/// Valider et frittstående uttrykk (et objekts definisjon).
pub(crate) fn check(state: &State, expr: &Expr) -> Result<Checked, GeoError> {
    // Først: hører uttrykket til rommet konstruksjonen tolker i?
    crate::space::gate(state, expr)?;
    if symbolic::contains(expr, &StateLookup(state)) {
        return symbolic::check(state, expr);
    }
    if let Some(checked) = engines().find_map(|engine| engine.check(state, expr)) {
        return checked;
    }
    let mut parents = BTreeSet::new();
    let p = &mut parents;
    let kind = match expr {
        Expr::Assign { params: Some(params), pieces, .. } => {
            let distinct = params.iter().enumerate().all(|(i, p)| !params[..i].contains(p));
            if params.is_empty() || !distinct {
                return Err(invalid(msg!("geo.functionVariables")));
            }
            for piece in pieces {
                walk(state, &piece.value, params, p)?;
            }
            ObjectKind::Function
        }
        Expr::Tuple(items) if items.len() == 2 => {
            for item in items {
                walk(state, item, &[], p)?;
            }
            ObjectKind::Point
        }
        Expr::Text(text) => {
            // Verdiene teksten viser, er foreldre.
            crate::text::parents(state, text, p);
            ObjectKind::Text
        }
        e if text_parts(e).is_some() => {
            let parts = text_parts(e).ok_or_else(|| invalid(msg!("geo.invalidText")))?;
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
                _ => return Err(invalid(msg!("geo.textPosition"))),
            }
            ObjectKind::Text
        }
        Expr::Call { name, .. } if text_command(name).is_some() => {
            return Err(invalid(msg!("geo.textForm")));
        }
        Expr::Equation { lhs, rhs } => {
            if !uses_coordinates(expr) {
                return Err(invalid(msg!("geo.equationVariables")));
            }
            let bound = coordinate_names();
            walk(state, lhs, &bound, p)?;
            walk(state, rhs, &bound, p)?;
            if is_linear_equation(expr) {
                ObjectKind::Line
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
        e if crate::ode::is_call(e) => return crate::ode::check(state, e),
        e if curve_parts(e).is_some() => {
            let curve = curve_parts(e).ok_or_else(|| invalid(msg!("geo.invalidCurve")))?;
            let bound = [curve.param.to_owned()];
            walk(state, curve.x, &bound, p)?;
            walk(state, curve.y, &bound, p)?;
            walk(state, curve.from, &[], p)?;
            walk(state, curve.to, &[], p)?;
            ObjectKind::Curve
        }
        Expr::Call { name, .. } if is_curve(name) => {
            return Err(invalid(msg!("geo.curveForm")));
        }
        other => {
            walk(state, other, &[], p)?;
            match other {
                Expr::Unary { op: UnaryOp::Degree, .. } => ObjectKind::Angle,
                // Vinkelen mellom to vektorer.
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
    // Vektorregning og listekommandoer.
    for engine in engines() {
        if engine.walk(state, expr, bound, parents)? {
            return Ok(());
        }
    }
    // En likhet kan stå som vilkår i `If` og i logiske uttrykk.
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
                    // `Volum(Kube(A, B))`.
                    if let Some(nested) = crate::space::check_nested(state, arg) {
                        let nested = nested?;
                        parents.extend(nested.parents);
                        kinds.push(nested.kind);
                        continue;
                    }
                    // `Avstand((0, 0), A)`; ikke inne i funksjoner, der
                    // argumentet ville blitt laget på nytt for hver `x`.
                    if bound.is_empty() && !matches!(arg, Expr::Symbol(_)) {
                        let written = crate::inline::check_argument(state, arg)?;
                        parents.extend(written.parents);
                        kinds.push(written.kind);
                        continue;
                    }
                    let Expr::Symbol(s) = arg else {
                        return Err(GeoError::InvalidExpression(msg!(
                            "geo.objectNames",
                            name = name
                        )));
                    };
                    if bound.contains(s) {
                        return Err(GeoError::InvalidExpression(msg!(
                            "geo.boundVariable",
                            name = name,
                            variable = s
                        )));
                    }
                    let object = state.by_name(s)?;
                    parents.insert(object.id);
                    kinds.push(object.kind);
                }
                if !h.accepts(&kinds) {
                    return Err(GeoError::InvalidExpression(msg!(
                        "geo.notTheseObjects",
                        name = name
                    )));
                }
                return Ok(());
            }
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
        _ => return Err(invalid(msg!("geo.notNumberExpression"))),
    }
    Ok(())
}

/// Navnene uttrykket må finne blant objektene: symboler som ikke er bundet av en funksjon, en
/// kurve eller en likning.
pub(crate) fn free_names(expr: &Expr) -> BTreeSet<String> {
    // Variablene i `f(x, y)` blir aldri glidere.
    if let Some(mut names) = crate::ode::free_names(expr) {
        distributions::flag_names().for_each(|flag| {
            names.remove(flag);
        });
        return names;
    }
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
    // `sann` og `usann` skal aldri bli glidere.
    distributions::flag_names().for_each(|flag| {
        names.remove(flag);
    });
    names
}

/// Alle navn på brukerfunksjoner som kalles i uttrykket.
pub(crate) fn called_names(expr: &Expr, out: &mut BTreeSet<String>) {
    if let Expr::Call { name, .. } = expr
        && !is_builtin_function(name)
        && !is_hook(name)
        && skolecas_num::distribution_command(name).is_none()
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
        Expr::Call { name, args } if is_curve(name) && args.len() == 5 => {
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
        // Verdiene en tekst viser.
        Expr::Text(text) => *text = crate::text::rename(text, old, new),
        Expr::Assign { params, pieces, .. } => {
            let params = params.clone().unwrap_or_default();
            for piece in pieces {
                rename_references(&mut piece.value, old, new, &params)?;
                if let Some(condition) = &mut piece.condition {
                    rename_references(condition, old, new, &params)?;
                }
            }
        }
        other => {
            for child in other.children_mut() {
                rename_references(child, old, new, bound)?;
            }
        }
    }
    Ok(())
}

/// Konstruksjonen sett fra evaluatoren: tall, vinkler og linjestykkelengder som variabler,
/// brukerfunksjoner som kall og målefunksjoner (`x(A)`, `Area(poly1)`) på objekter.
///
/// Miljøet husker verdien av funksjonskall så lenge det lever, så `a_n(x) = a_{n-1}(x) +
/// a_{n-1}(x)` koster n kall og ikke 2^n. Det holder fordi tilstanden er lånt uforanderlig og
/// verdien av et kall bare avhenger av den og argumentene: kroppen regnes ut med parametrene
/// bundet rett over miljøet, og ingen innebygd funksjon er tilfeldig. Et skrevet objekt som
/// argument til en målefunksjon (`Avstand((0, 0), A)`) regnes ut i en kladd der symbolske svar og
/// geometriske steder har tidsgrenser, men det er ikke lov inne i funksjoner (se `walk`), og
/// 3D-argumentene (`Volum(Kube(A, B))`) regnes ut uten tidsgrense.
pub(crate) struct GeoEnv<'a> {
    state: &'a State,
    depth: Cell<u32>,
    calls: Cell<u32>,
    /// Nådde en utregning med dette miljøet taket for dybde eller kall? Nullstilles aldri.
    limited: Cell<bool>,
    /// Hvor mange ganger taket er nådd. Øker det under et kall, er verdien ukjent og huskes ikke.
    limit_hits: Cell<u64>,
    /// Verdiene av kall regnet ut uten å nå taket, med hvor mange nivåer av funksjonskall
    /// utregningen gikk ned. Treff teller ikke mot `MAX_CALLS`, siden de ikke koster en
    /// utregning; taket gjelder arbeidet som faktisk gjøres.
    known: RefCell<HashMap<Key, (f64, u32)>>,
    /// Dypeste nivå utregningen som pågår har nådd, også gjennom treff i `known`.
    reach: Cell<u32>,
    /// Svar `NaN` på hvert funksjonskall etter at taket er nådd, i stedet for å regne på nytt.
    stop_at_limit: bool,
}

/// En utregning nådde taket for dybde eller antall funksjonskall, så verdien er ukjent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitReached;

impl<'a> GeoEnv<'a> {
    pub(crate) fn new(state: &'a State) -> Self {
        GeoEnv {
            state,
            depth: Cell::new(0),
            calls: Cell::new(0),
            limited: Cell::new(false),
            limit_hits: Cell::new(0),
            known: RefCell::new(HashMap::new()),
            reach: Cell::new(0),
            stop_at_limit: false,
        }
    }

    /// Som [`GeoEnv::new`], men når én utregning har nådd taket, svarer alle senere funksjonskall
    /// `NaN` med en gang. For sampling av ett objekt i mange punkter, der taket ellers ville
    /// blitt regnet ut på nytt i hvert punkt.
    pub(crate) fn stopping(state: &'a State) -> Self {
        GeoEnv { stop_at_limit: true, ..GeoEnv::new(state) }
    }

    /// Har en utregning med dette miljøet nådd taket for dybde eller kall?
    pub(crate) fn limit_reached(&self) -> bool {
        self.limited.get()
    }

    pub(crate) fn state(&self) -> &'a State {
        self.state
    }

    /// Verdien av et funksjonsobjekt. `None` hvis det ikke er en funksjon av så mange variabler.
    pub(crate) fn function(&self, id: ObjectId, args: &[f64]) -> Option<f64> {
        let object = self.state.objects.get(&id)?;
        let Some(Expr::Assign { params: Some(params), pieces, .. }) = object.effective_expr()
        else {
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
        if self.stop_at_limit && self.limited.get() {
            return Some(self.hit_limit());
        }
        let depth = self.depth.get();
        let key = self.key(id, pieces, args);
        if let Some(key) = &key
            && let Some((value, frames)) = self.known.borrow().get(key).copied()
            // Når kjeden under kallet ville nådd dybdetaket herfra, regnes kallet ut på nytt, så
            // taket slår til i samme underkall som uten hukommelse. For kalltaket kan hukommelsen
            // avgjøre om taket nås, siden treff ikke teller.
            && depth + frames <= MAX_DEPTH
        {
            self.reach.set(self.reach.get().max(depth + frames));
            return Some(value);
        }
        let hits = self.limit_hits.get();
        let outer = self.reach.replace(depth + 1);
        let result = self.evaluate(params, pieces, args);
        let reach = self.reach.get();
        self.reach.set(outer.max(reach));
        if let Some(key) = key
            && self.limit_hits.get() == hits
        {
            let mut known = self.known.borrow_mut();
            if known.len() >= MAX_KNOWN {
                known.clear();
            }
            known.insert(key, (result, reach - depth));
        }
        Some(result)
    }

    /// Taket for dybde eller kall er nådd: verdien er ukjent.
    fn hit_limit(&self) -> f64 {
        self.limited.set(true);
        self.limit_hits.set(self.limit_hits.get() + 1);
        f64::NAN
    }

    /// Nøkkelen et kall huskes under, eller `None` når det ikke huskes: kall rett fra et uttrykk
    /// (dybde 0) gjentas sjelden med samme argumenter, og funksjoner av mange variabler er sjeldne.
    /// Delte forskrifter med grenser huskes heller ikke: typesjekken går ikke gjennom grensene, så
    /// de kan måle et skrevet objekt som regnes ut med tidsgrense (`expression::check`).
    fn key(&self, id: ObjectId, pieces: &[skolecas_expr::Piece], args: &[f64]) -> Option<Key> {
        if self.depth.get() == 0
            || args.len() > MAX_KEY_ARGS
            || pieces.iter().any(|p| p.condition.is_some())
        {
            return None;
        }
        let mut bits = [0; MAX_KEY_ARGS];
        for (b, a) in bits.iter_mut().zip(args) {
            *b = a.to_bits();
        }
        Some((id, args.len(), bits))
    }

    /// Verdien av forskriften med argumentene bundet. Én delt forskrift regnes med biten der
    /// argumentet ligger; ligger det utenfor alle bitene, er funksjonen udefinert.
    fn evaluate(&self, params: &[String], pieces: &[skolecas_expr::Piece], args: &[f64]) -> f64 {
        let chosen = match (params, args) {
            ([param, ..], [x, ..]) => {
                skolecas_expr::pieces::index_at(pieces, param, *x, self).map(|i| &pieces[i])
            }
            _ => pieces.first(),
        };
        let Some(skolecas_expr::Piece { value, .. }) = chosen else {
            return f64::NAN;
        };
        // Taket sjekkes etter valget av bit, så kall i grensene teller før kroppen kjøres.
        if self.depth.get() >= MAX_DEPTH || self.calls.get() >= MAX_CALLS {
            return self.hit_limit();
        }
        self.depth.set(self.depth.get() + 1);
        self.calls.set(self.calls.get() + 1);
        let result = eval_bound(value, params, args, self);
        self.depth.set(self.depth.get() - 1);
        result
    }
}

impl Env for GeoEnv<'_> {
    fn var(&self, name: &str) -> Option<f64> {
        let Ok(object) = self.state.by_name(name) else {
            let flag = distributions::flag_value(name);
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
        let Ok(object) = self.state.by_name(name) else { return distributions::call(name, args) };
        self.function(object.id, args)
    }

    fn call_expr(&self, name: &str, args: &[Expr]) -> Option<Result<f64, EvalError>> {
        if let Some(value) = engines().find_map(|engine| engine.call_value(self, name, args)) {
            return Some(value);
        }
        let hook = hook(name)?;
        let objects = args
            .iter()
            .map(|a| match a {
                Expr::Symbol(s) => {
                    self.state.by_name(s).ok().map(|o| (o.kind, Cow::Borrowed(&o.value)))
                }
                // Samme fordeling som i typesjekken.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Construction;

    fn define(c: &mut Construction, text: &str) -> ObjectId {
        let expr = c.parse(text).unwrap_or_else(|e| panic!("{text}: {}", e.message));
        c.input(expr).unwrap_or_else(|e| panic!("{text}: {e}"))[0]
    }

    /// `e_n(x) = e_{n-1}(x) + e_{n-1}(x + 2^-n)`: alle argumentene er ulike, så hukommelsen treffer
    /// aldri, og `e_14` trenger 32 767 kall.
    fn exploding(c: &mut Construction, top: i32) -> ObjectId {
        let mut id = define(c, "e_0(x) = x");
        for i in 1..=top {
            let step = 0.5f64.powi(i);
            id = define(c, &format!("e_{i}(x) = e_{p}(x) + e_{p}(x + {step})", p = i - 1));
        }
        id
    }

    #[test]
    fn a_value_reached_at_the_limit_is_not_remembered() {
        let mut c = Construction::new();
        let top = exploding(&mut c, 14);
        // Taket gir NaN i betingelsen, men `g` får likevel et tall; det må ikke huskes.
        let g = define(&mut c, "g(x) = If(e_14(x) > 0, 1, 2)");
        let h = define(&mut c, "h(x) = g(x) + g(x)");
        let env = GeoEnv::new(&c.state);
        assert!(env.function(h, &[1.0]).is_some());
        assert!(env.limit_reached());
        let known = env.known.borrow();
        for id in [g, top] {
            assert!(!known.keys().any(|(k, ..)| *k == id), "{id:?} er husket");
        }
        // Kall som ble ferdige før taket, er ekte verdier og huskes.
        assert!(!known.is_empty());
        assert!(known.values().all(|(v, _)| v.is_finite()));
    }

    #[test]
    fn the_depth_limit_holds_even_when_the_bottom_is_known() {
        let mut c = Construction::new();
        let mut ids = vec![define(&mut c, "a_0(x) = x")];
        for i in 1..=70 {
            ids.push(define(&mut c, &format!("a_{i}(x) = a_{}(x) + 1", i - 1)));
        }
        // Taket går ved samme ledd med og uten husket bunn: 64 nivåer går, 65 går ikke.
        for warm in [false, true] {
            let env = GeoEnv::new(&c.state);
            if warm {
                // `a_20(1)` husker `a_0` … `a_19` ved 1.
                assert_eq!(env.function(ids[20], &[1.0]), Some(21.0));
                assert!(env.known.borrow().keys().any(|(k, ..)| *k == ids[0]));
            }
            assert_eq!(env.function(ids[63], &[1.0]), Some(64.0), "{warm}");
            assert!(!env.limit_reached(), "{warm}");
            assert!(env.function(ids[64], &[1.0]).is_some_and(f64::is_nan), "{warm}");
            assert!(env.limit_reached(), "{warm}");
            assert!(env.function(ids[70], &[1.0]).is_some_and(f64::is_nan), "{warm}");
        }
    }

    /// Et husket kall som ikke får plass i dybden herfra, regnes ut på nytt, så svaret blir det
    /// samme som uten hukommelse. `b(x)^0` gir 1 også når `b` når taket (NaN^0 = 1).
    #[test]
    fn a_remembered_call_too_deep_here_gives_the_same_answer_as_without_memory() {
        let mut c = Construction::new();
        define(&mut c, "b(x) = x");
        let f = define(&mut c, "f(x) = b(x)^0");
        let shallow = define(&mut c, "w(x) = f(x)");
        let mut chain = vec![define(&mut c, "c_0(x) = f(x)")];
        for i in 1..=66 {
            chain.push(define(&mut c, &format!("c_{i}(x) = c_{}(x)", i - 1)));
        }
        for (i, top) in chain.into_iter().enumerate() {
            let cold = GeoEnv::new(&c.state).function(top, &[1.0]);
            let warm = GeoEnv::new(&c.state);
            warm.function(shallow, &[1.0]);
            assert!(remembers(&warm, f));
            let warm = warm.function(top, &[1.0]);
            assert_eq!(cold.map(f64::to_bits), warm.map(f64::to_bits), "c_{i}");
        }
    }

    /// Grensene i en delt forskrift typesjekkes ikke som kroppen, så slike kall huskes ikke.
    #[test]
    fn a_piecewise_function_with_bounds_is_not_remembered() {
        let mut c = Construction::new();
        let p = define(&mut c, "p(x) := 7, x > 0; 3, x <= 0");
        let q = define(&mut c, "q(x) = p(x) + p(x)");
        let env = GeoEnv::new(&c.state);
        assert_eq!(env.function(q, &[1.0]), Some(14.0));
        assert!(!remembers(&env, p));
    }

    fn remembers(env: &GeoEnv<'_>, id: ObjectId) -> bool {
        env.known.borrow().keys().any(|(k, ..)| *k == id)
    }

    /// En ekte udefinert verdi (utenfor definisjonsmengden) er en verdi som kan huskes.
    #[test]
    fn an_undefined_value_is_remembered() {
        let mut c = Construction::new();
        let h = define(&mut c, "h(x) = sqrt(x)");
        let k = define(&mut c, "k(x) = h(x) + h(x)");
        let env = GeoEnv::new(&c.state);
        assert!(env.function(k, &[-1.0]).is_some_and(f64::is_nan));
        assert!(!env.limit_reached());
        assert!(remembers(&env, h));
    }

    /// Hukommelsen bygger på at en funksjon ikke kan måle et skrevet objekt, som regnes ut i en
    /// kladd med tidsgrenser. Utenfor funksjoner går det.
    #[test]
    fn a_function_cannot_measure_a_written_object() {
        let mut c = Construction::new();
        define(&mut c, "A = (0, 3)");
        assert_eq!(c.eval(&c.parse("Distance(A, Line((0, 0), (1, 0)))").unwrap()), Ok(3.0));
        let f = c.parse("f(x) = x + Distance(A, Line((0, 0), (1, 0)))").unwrap();
        assert!(c.input(f).is_err());
    }
}
