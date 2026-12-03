//! Uttrykk som viser til objekter: validering, avhengigheter og evaluering.
//!
//! All utregning går gjennom [`skolecas_expr::eval_f64`]; her ligger bare oppslagene. Måle­funksjonene
//! (`x(A)`, `Distance(A, B)` …) er [`Env::call`]-kroker. Argumentene deres er objekter og ikke tall,
//! så før evaluering skrives de om til `@navn`, som [`GeoEnv`] gir tilbake som en objekt-id.

use std::collections::BTreeSet;

use skolecas_expr::{BindVar, Env, Expr, UnaryOp, eval_f64, is_builtin_function};

use crate::compute::measure;
use crate::construction::State;
use crate::{GeoError, GeoValue, ObjectId, ObjectKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hook {
    X,
    Y,
    Distance,
    Angle,
    Area,
    Slope,
    Length,
    Radius,
    Perimeter,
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
];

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
        match (self, kinds) {
            (Hook::X | Hook::Y, [k]) => matches!(k, K::Point | K::Vector),
            (Hook::Distance, [a, b]) => {
                (*a == K::Point && (*b == K::Point || b.is_straight()))
                    || (*b == K::Point && a.is_straight())
            }
            (Hook::Angle, [a, b, c]) => [a, b, c].iter().all(|k| **k == K::Point),
            (Hook::Area | Hook::Perimeter, [k]) => matches!(k, K::Polygon | K::Circle),
            (Hook::Slope, [k]) => k.has_direction(),
            (Hook::Length, [k]) => matches!(k, K::Segment | K::Vector),
            (Hook::Radius, [k]) => *k == K::Circle,
            _ => false,
        }
    }

    fn apply(self, v: &[&GeoValue]) -> Option<f64> {
        match (self, v) {
            (Hook::X, [GeoValue::Point(p)]) => Some(p.x),
            (Hook::Y, [GeoValue::Point(p)]) => Some(p.y),
            (Hook::X, [GeoValue::Vector { start, end }]) => Some(end.x - start.x),
            (Hook::Y, [GeoValue::Vector { start, end }]) => Some(end.y - start.y),
            (Hook::Distance, [a, b]) => measure::distance(a, b),
            (Hook::Angle, [a, b, c]) => {
                measure::angle(a.as_point()?, b.as_point()?, c.as_point()?).map(|a| a.radians)
            }
            (Hook::Area, [a]) => measure::area(a),
            (Hook::Perimeter, [a]) => measure::perimeter(a),
            (Hook::Slope, [a]) => measure::slope(a),
            (Hook::Length, [a]) => measure::length(a),
            (Hook::Radius, [a]) => a.as_circle().map(|c| c.1),
            _ => None,
        }
    }
}

/// Resultatet av å validere et uttrykk mot konstruksjonen.
pub(crate) struct Checked {
    pub kind: ObjectKind,
    pub parents: Vec<ObjectId>,
    pub compiled: Expr,
}

/// Valider et frittstående uttrykk (et objekts definisjon eller en spørring).
pub(crate) fn check(state: &State, expr: &Expr) -> Result<Checked, GeoError> {
    let mut parents = BTreeSet::new();
    let (kind, compiled) = match expr {
        Expr::Assign { name, params: Some(params), value } => {
            let distinct = params.iter().enumerate().all(|(i, p)| !params[..i].contains(p));
            if params.is_empty() || !distinct {
                return Err(GeoError::InvalidExpression(
                    "en funksjon trenger ulike variabler".into(),
                ));
            }
            let value = walk(state, value, params, &mut parents)?;
            let compiled = Expr::Assign {
                name: name.clone(),
                params: Some(params.clone()),
                value: Box::new(value),
            };
            (ObjectKind::Function, compiled)
        }
        Expr::Tuple(items) if items.len() == 2 => {
            let items = items
                .iter()
                .map(|e| walk(state, e, &[], &mut parents))
                .collect::<Result<_, _>>()?;
            (ObjectKind::Point, Expr::Tuple(items))
        }
        other => {
            let kind = match other {
                Expr::Unary { op: UnaryOp::Degree, .. } => ObjectKind::Angle,
                _ => ObjectKind::Number,
            };
            (kind, walk(state, other, &[], &mut parents)?)
        }
    };
    Ok(Checked { kind, parents: parents.into_iter().collect(), compiled })
}

/// Valider et uttrykk som må gi et tall.
pub(crate) fn check_numeric(state: &State, expr: &Expr) -> Result<Checked, GeoError> {
    let mut parents = BTreeSet::new();
    let compiled = walk(state, expr, &[], &mut parents)?;
    Ok(Checked { kind: ObjectKind::Number, parents: parents.into_iter().collect(), compiled })
}

fn walk(
    state: &State,
    expr: &Expr,
    bound: &[String],
    parents: &mut BTreeSet<ObjectId>,
) -> Result<Expr, GeoError> {
    let go = |e: &Expr, parents: &mut BTreeSet<ObjectId>| walk(state, e, bound, parents);
    Ok(match expr {
        Expr::Number(_) | Expr::Constant(_) => expr.clone(),
        Expr::Unary { op, expr } => Expr::unary(*op, go(expr, parents)?),
        Expr::Binary { op, lhs, rhs } => Expr::binary(*op, go(lhs, parents)?, go(rhs, parents)?),
        Expr::Relation { op, lhs, rhs } => {
            Expr::relation(*op, go(lhs, parents)?, go(rhs, parents)?)
        }
        Expr::Symbol(name) => {
            if !bound.contains(name) {
                let object = state.by_name(name)?;
                if !object.kind.is_numeric() {
                    return Err(GeoError::WrongType { name: name.clone(), found: object.kind });
                }
                parents.insert(object.id);
            }
            expr.clone()
        }
        Expr::Call { name, args } => {
            if let Some(h) = hook(name) {
                let mut kinds = Vec::new();
                let mut compiled = Vec::new();
                for arg in args {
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
                    compiled.push(Expr::symbol(format!("@{s}")));
                }
                if !h.accepts(&kinds) {
                    return Err(GeoError::InvalidExpression(format!(
                        "«{name}» kan ikke brukes på disse objektene"
                    )));
                }
                return Ok(Expr::call(name.clone(), compiled));
            }
            if !is_builtin_function(name) && name != "If" {
                let object = state.by_name(name)?;
                let arity = match object.definition.expr() {
                    Some(Expr::Assign { params: Some(p), .. }) => p.len(),
                    _ => {
                        return Err(GeoError::WrongType { name: name.clone(), found: object.kind });
                    }
                };
                if arity != args.len() {
                    return Err(GeoError::InvalidExpression(format!(
                        "feil antall argumenter til «{name}»"
                    )));
                }
                parents.insert(object.id);
            }
            let args = args.iter().map(|a| go(a, parents)).collect::<Result<_, _>>()?;
            Expr::call(name.clone(), args)
        }
        _ => {
            return Err(GeoError::InvalidExpression("uttrykket gir ikke et tall".into()));
        }
    })
}

/// Gi nytt navn til alle henvisninger til et objekt. Bundne funksjonsvariabler røres ikke.
pub(crate) fn rename_references(
    expr: &mut Expr,
    old: &str,
    new: &str,
    bound: &[String],
) -> Result<(), GeoError> {
    let is_bound = |s: &str| bound.iter().any(|b| b == s);
    match expr {
        Expr::Symbol(s) if s == old && !is_bound(old) => {
            if is_bound(new) {
                return Err(GeoError::NameCaptured(new.to_owned()));
            }
            *s = new.to_owned();
        }
        Expr::Call { name, args } => {
            if name == old {
                *name = new.to_owned();
            }
            for a in args {
                rename_references(a, old, new, bound)?;
            }
        }
        Expr::Unary { expr, .. } => rename_references(expr, old, new, bound)?,
        Expr::Binary { lhs, rhs, .. } | Expr::Relation { lhs, rhs, .. } => {
            rename_references(lhs, old, new, bound)?;
            rename_references(rhs, old, new, bound)?;
        }
        Expr::Tuple(items) => {
            for item in items {
                rename_references(item, old, new, bound)?;
            }
        }
        Expr::Assign { params, value, .. } => {
            let params = params.clone().unwrap_or_default();
            rename_references(value, old, new, &params)?;
        }
        _ => {}
    }
    Ok(())
}

/// Konstruksjonen sett fra evaluatoren: tall, vinkler og linjestykkelengder som variabler,
/// brukerfunksjoner og målefunksjoner som kall.
///
/// Uttrykk som måler på objekter (`x(A)`) må regnes ut med [`crate::Construction::eval`], som
/// forbereder argumentene; dette miljøet brukes direkte for tall og funksjoner.
pub struct GeoEnv<'a> {
    pub(crate) state: &'a State,
}

impl Env for GeoEnv<'_> {
    fn var(&self, name: &str) -> Option<f64> {
        if let Some(handle) = name.strip_prefix('@') {
            return self.state.by_name(handle).ok().map(|o| o.id.0 as f64);
        }
        let object = self.state.by_name(name).ok()?;
        object.kind.is_numeric().then(|| object.value.as_number().unwrap_or(f64::NAN))
    }

    fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
        if let Some(h) = hook(name) {
            let values: Vec<&GeoValue> = args
                .iter()
                .map(|a| self.state.objects.get(&ObjectId(*a as u64)).map(|o| &o.value))
                .collect::<Option<_>>()?;
            return Some(h.apply(&values).unwrap_or(f64::NAN));
        }
        let object = self.state.by_name(name).ok()?;
        eval_function(self.state, object.id, args)
    }
}

pub(crate) fn eval_function(state: &State, id: ObjectId, args: &[f64]) -> Option<f64> {
    let object = state.objects.get(&id)?;
    let Some(Expr::Assign { params: Some(params), value, .. }) = &object.compiled else {
        return None;
    };
    if params.len() != args.len() {
        return None;
    }
    if !object.value.is_defined() {
        return Some(f64::NAN);
    }
    Some(eval_bound(value, params, args, &GeoEnv { state }))
}

fn eval_bound(body: &Expr, params: &[String], args: &[f64], env: &dyn Env) -> f64 {
    match (params.split_first(), args.split_first()) {
        (Some((name, params)), Some((value, args))) => {
            eval_bound(body, params, args, &BindVar { name, value: *value, parent: env })
        }
        _ => eval_f64(body, env).unwrap_or(f64::NAN),
    }
}
