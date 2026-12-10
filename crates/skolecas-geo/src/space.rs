//! 3D-objektene i konstruksjonen.
//!
//! Et 3D-objekt er et vanlig uttrykksobjekt ([`crate::Definition::Expression`]): et punkt
//! `(1, 2, 3)`, en flate `z = x^2 + y^2`, en kurve `Kurve(cos(t), sin(t), t, t, 0, 10)` eller en
//! kommando som `Kule(M, 2)`. Lagring, omdøping, glidere og angring virker dermed som for alt
//! annet. Her avgjøres hvilke uttrykk som hører til rommet, hvilken type de har og hva de blir.
//! Regningen gjøres av `skolecas-space`.

mod command;
mod forms;
mod gate;
mod measure;
mod nested;
mod scene;
mod tools;
mod value;

use skolecas_expr::Message;
use skolecas_expr::msg;
use std::collections::BTreeSet;

use skolecas_expr::commands::{self, Owner};
use skolecas_expr::{Env, Expr, eval_f64};
use skolecas_space::{Input3, Kind3, classify_with};

use crate::construction::{State, literal, literal_value};
use crate::expression::{self, Checked, GeoEnv};
use crate::polynomial;
use crate::symbolic;
use crate::{Construction, Definition, Dimension, GeoError, ObjectId, ObjectKind};

pub(crate) use gate::{check as gate, check_row as gate_row, room};
pub(crate) use measure::{accepts, apply, involves_space};
pub(crate) use nested::{check as check_nested, value as nested_value};
pub use tools::{SpaceClick, SpaceTool, SpaceToolSession};
pub use value::{Solid, SpaceValue};

/// Navnet og typen til alle 3D-typene.
impl ObjectKind {
    /// Hører typen til rommet?
    pub fn is_space(self) -> bool {
        use ObjectKind as K;
        matches!(
            self,
            K::Point3
                | K::Vector3
                | K::Line3
                | K::Segment3
                | K::Plane
                | K::Sphere
                | K::Circle3
                | K::Polygon3
                | K::Solid
                | K::Surface
                | K::Curve3
        )
    }
}

/// Et uttrykk som av formen alene hører til rommet.
pub(crate) enum Shaped<'a> {
    /// `(1, 2, 3)`.
    Point(&'a [Expr]),
    /// Likning der `z` inngår.
    Equation,
    Curve {
        components: [&'a Expr; 3],
        param: &'a str,
        range: Option<[&'a Expr; 2]>,
    },
    Surface {
        components: [&'a Expr; 3],
        params: [&'a str; 2],
        ranges: Option<[[&'a Expr; 2]; 2]>,
    },
}

fn triple(expr: &Expr) -> Option<[&Expr; 3]> {
    match expr {
        Expr::Tuple(items) => match items.as_slice() {
            [a, b, c] => Some([a, b, c]),
            _ => None,
        },
        _ => None,
    }
}

fn symbol(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Symbol(s) => Some(s),
        _ => None,
    }
}

/// Formen uttrykket har av oppbygningen alene, uten hensyn til rommet konstruksjonen tolker i.
pub(crate) fn shaped_syntax(expr: &Expr) -> Option<Shaped<'_>> {
    match expr {
        Expr::Tuple(items) if items.len() == 3 => Some(Shaped::Point(items)),
        Expr::Equation { .. } if expr.free_symbols().contains("z") => Some(Shaped::Equation),
        Expr::Assign { params: Some(params), pieces, .. } => {
            let [piece] = pieces.as_slice() else { return None };
            let components = triple(&piece.value)?;
            match params.as_slice() {
                [t] => Some(Shaped::Curve { components, param: t, range: None }),
                [u, v] if u != v => {
                    Some(Shaped::Surface { components, params: [u, v], ranges: None })
                }
                _ => None,
            }
        }
        Expr::Call { name, args } if expression::is_curve(name) => match args.as_slice() {
            [value, t, a, b] => Some(Shaped::Curve {
                components: triple(value)?,
                param: symbol(t)?,
                range: Some([a, b]),
            }),
            [x, y, z, t, a, b] => Some(Shaped::Curve {
                components: [x, y, z],
                param: symbol(t)?,
                range: Some([a, b]),
            }),
            _ => None,
        },
        Expr::Call { name, args } if commands::find(Owner::Surface, name).is_some() => {
            let (components, rest) = match args.as_slice() {
                [value, rest @ ..] if rest.len() == 6 => (triple(value)?, rest),
                [x, y, z, rest @ ..] if rest.len() == 6 => ([x, y, z], rest),
                _ => return None,
            };
            let [u, a, b, v, c, d] = rest else { return None };
            let (u, v) = (symbol(u)?, symbol(v)?);
            (u != v).then_some(Shaped::Surface {
                components,
                params: [u, v],
                ranges: Some([[a, b], [c, d]]),
            })
        }
        _ => None,
    }
}

/// Formen uttrykket har i rommet konstruksjonen tolker i. I rommet er også en likning i `x` og `y`
/// uten `z` en form: `y = 2x` og `x + y = 4` er plan, `x^2 + y^2 = 4` en sylinder.
pub(crate) fn shaped<'a>(state: &State, expr: &'a Expr) -> Option<Shaped<'a>> {
    shaped_syntax(expr).or_else(|| match expr {
        Expr::Equation { .. }
            if state.dimension == Dimension::Space && expression::mentions_coordinate(expr) =>
        {
            Some(Shaped::Equation)
        }
        _ => None,
    })
}

/// Skal uttrykket beholdes som det er, uten å bli til en funksjon av `x`?
pub(crate) fn is_space_value(state: &State, expr: &Expr) -> bool {
    shaped(state, expr).is_some()
        || matches!(expr, Expr::Call { name, args } if claims(state, name, args))
}

/// Er kallet en 3D-kommando: en egen 3D-kommando, eller en felles kommando brukt på 3D-objekter?
pub(crate) fn claims(state: &State, name: &str, args: &[Expr]) -> bool {
    command::find(state, name, args).is_some()
}

/// Kommandoer med to løsninger (`Skjæring(linje, kule)`) deles i ett uttrykk per løsning.
pub(crate) fn split(state: &State, expr: &Expr) -> Option<Vec<Expr>> {
    let (name, value) = match expr {
        Expr::Assign { name, params: None, pieces } => (Some(name), &pieces[0].value),
        other => (None, other),
    };
    let Expr::Call { name: call, args } = value else { return None };
    command::needs_index(state, call, args).then(|| {
        (1..=2)
            .map(|index| {
                let value = Expr::call(
                    call.clone(),
                    args.iter().cloned().chain([Expr::int(index)]).collect(),
                );
                match name.filter(|_| index == 1) {
                    Some(name) => Expr::assign(name.clone(), None, value),
                    None => value,
                }
            })
            .collect()
    })
}

fn invalid(message: Message) -> GeoError {
    GeoError::InvalidExpression(message)
}

/// Typesjekk et 3D-uttrykk. `None` når uttrykket ikke hører til rommet.
pub(crate) fn check(state: &State, expr: &Expr) -> Option<Result<Checked, GeoError>> {
    if let Some(shape) = shaped(state, expr) {
        return Some(check_shaped(state, expr, shape));
    }
    let Expr::Call { name, args } = expr else { return None };
    if measure::is_angle(state, name, args) {
        let mut parents = BTreeSet::new();
        return Some(expression::walk(state, expr, &[], &mut parents).map(|()| Checked {
            kind: ObjectKind::Angle,
            parents: parents.into_iter().collect(),
        }));
    }
    command::find(state, name, args).map(|cmd| command::check(state, cmd, args))
}

/// Typen en form i rommet får. Den følger av oppbygningen, også når uttrykket regnes av den
/// symbolske motoren.
pub(crate) fn shaped_kind(state: &State, expr: &Expr) -> Option<ObjectKind> {
    shaped(state, expr).map(|shape| kind_of_shape(expr, &shape))
}

fn kind_of_shape(expr: &Expr, shape: &Shaped<'_>) -> ObjectKind {
    match shape {
        Shaped::Point(_) => ObjectKind::Point3,
        Shaped::Equation => match expr {
            Expr::Equation { lhs, rhs } if polynomial::is_linear(lhs, rhs, &polynomial::PLANE) => {
                ObjectKind::Plane
            }
            _ => ObjectKind::Surface,
        },
        Shaped::Curve { .. } => ObjectKind::Curve3,
        Shaped::Surface { .. } => ObjectKind::Surface,
    }
}

fn check_shaped(state: &State, expr: &Expr, shape: Shaped<'_>) -> Result<Checked, GeoError> {
    let mut parents = BTreeSet::new();
    let p = &mut parents;
    let kind = kind_of_shape(expr, &shape);
    match shape {
        Shaped::Point(items) => {
            for item in items {
                expression::walk(state, item, &[], p)?;
            }
        }
        Shaped::Equation => {
            let Expr::Equation { lhs, rhs } = expr else {
                return Err(invalid(msg!("geo.invalidEquation")));
            };
            let bound: Vec<String> = expression::COORDINATES.map(str::to_owned).to_vec();
            expression::walk(state, lhs, &bound, p)?;
            expression::walk(state, rhs, &bound, p)?;
        }
        Shaped::Curve { components, param, range } => {
            let bound = [param.to_owned()];
            for c in components {
                expression::walk(state, c, &bound, p)?;
            }
            for r in range.into_iter().flatten() {
                expression::walk(state, r, &[], p)?;
            }
        }
        Shaped::Surface { components, params, ranges } => {
            let bound = params.map(str::to_owned);
            for c in components {
                expression::walk(state, c, &bound, p)?;
            }
            for r in ranges.into_iter().flatten().flatten() {
                expression::walk(state, r, &[], p)?;
            }
        }
    }
    Ok(Checked { kind, parents: parents.into_iter().collect() })
}

/// Verdien til et 3D-objekt med et uttrykk.
pub(crate) fn evaluate(state: &State, kind: ObjectKind, expr: &Expr) -> Option<SpaceValue> {
    let env = GeoEnv::new(state);
    if let Some(shape) = shaped(state, expr) {
        return Some(match shape {
            Shaped::Point(items) => SpaceValue::Point(value::eval_triple(items, &env)?),
            Shaped::Equation => match recognize(state, expr, &env)?.kind {
                Kind3::Plane(plane) if kind == ObjectKind::Plane => SpaceValue::Plane(plane),
                _ if kind == ObjectKind::Surface => SpaceValue::Surface,
                _ => return None,
            },
            Shaped::Curve { range, .. } => {
                if let Some([a, b]) = range {
                    let (a, b) = (eval_f64(a, &env).ok()?, eval_f64(b, &env).ok()?);
                    (a.is_finite() && b.is_finite() && a < b).then_some(())?;
                }
                SpaceValue::Curve
            }
            Shaped::Surface { ranges, .. } => {
                for [a, b] in ranges.into_iter().flatten() {
                    let (a, b) = (eval_f64(a, &env).ok()?, eval_f64(b, &env).ok()?);
                    (a.is_finite() && b.is_finite() && a < b).then_some(())?;
                }
                SpaceValue::Surface
            }
        });
    }
    let Expr::Call { name, args } = expr else { return None };
    command::evaluate(state, command::find(state, name, args)?, args)
}

/// Kjernens gjenkjenning, med de definerte funksjonene satt inn der den ser på oppbygningen.
fn recognize(state: &State, expr: &Expr, env: &dyn Env) -> Option<Input3> {
    classify_with(expr, env, &|e| symbolic::written_out(e, &symbolic::StateLookup(state)))
}

/// Det kjernen skal tesselere for en flate eller kurve gitt ved et uttrykk.
pub(crate) fn kind3(state: &State, expr: &Expr, env: &dyn Env) -> Option<Kind3> {
    let owned = |c: [&Expr; 3]| c.map(Expr::clone);
    Some(match shaped(state, expr) {
        Some(Shaped::Curve { components, param, range }) => Kind3::ParametricCurve {
            components: owned(components),
            param: param.to_owned(),
            range: range.map(|r| r.map(Expr::clone)),
        },
        Some(Shaped::Surface { components, params, ranges }) => Kind3::ParametricSurface {
            components: owned(components),
            params: params.map(str::to_owned),
            ranges: ranges.map(|r| r.map(|r| r.map(Expr::clone))),
        },
        Some(Shaped::Point(_)) => return None,
        // Likninger og funksjoner av to variabler gjenkjennes av kjernen.
        Some(Shaped::Equation) | None => {
            recognize(state, expr, env).map(|Input3 { kind, .. }| kind)?
        }
    })
}

/// Navnene uttrykket må finne blant objektene, når formen binder egne variabler. `None` ellers.
pub(crate) fn free_names(expr: &Expr) -> Option<BTreeSet<String>> {
    let (components, bound, ranges): (_, Vec<&str>, Vec<&Expr>) = match (expr, shaped_syntax(expr)?)
    {
        (Expr::Call { .. }, Shaped::Curve { components, param, range }) => {
            (components, vec![param], range.into_iter().flatten().collect())
        }
        (Expr::Call { .. }, Shaped::Surface { components, params, ranges }) => {
            (components, params.to_vec(), ranges.into_iter().flatten().flatten().collect())
        }
        _ => return None,
    };
    let mut names: BTreeSet<String> = components.iter().flat_map(|c| c.free_symbols()).collect();
    for b in bound {
        names.remove(b);
    }
    names.extend(ranges.iter().flat_map(|r| r.free_symbols()));
    for coordinate in expression::COORDINATES {
        names.remove(coordinate);
    }
    Some(names)
}

/// Gi nytt navn i en parameterform uten å røre parameterne. `None` for andre uttrykk.
pub(crate) fn rename(
    expr: &mut Expr,
    old: &str,
    new: &str,
    bound: &[String],
) -> Option<Result<(), GeoError>> {
    let params: Vec<String> = match (&*expr, shaped_syntax(expr)?) {
        (Expr::Call { .. }, Shaped::Curve { param, .. }) => vec![param.to_owned()],
        (Expr::Call { .. }, Shaped::Surface { params, .. }) => params.map(str::to_owned).to_vec(),
        _ => return None,
    };
    let Expr::Call { args, .. } = expr else { return None };
    let mut inner = bound.to_vec();
    inner.extend(params.iter().cloned());
    // Intervallgrensene er de to argumentene etter hver parameter.
    let mut in_range = 0;
    for arg in args {
        if matches!(arg, Expr::Symbol(s) if params.contains(s)) && in_range == 0 {
            in_range = 2;
            continue;
        }
        let scope = if in_range > 0 { bound } else { &inner };
        in_range = i32::max(in_range - 1, 0);
        if let Err(e) = expression::rename_references(arg, old, new, scope) {
            return Some(Err(e));
        }
    }
    Some(Ok(()))
}

/// Koordinatene i et punkt skrevet rett ut: `(1, -2, 0.5)`.
fn literal_point(expr: &Expr) -> Option<[f64; 3]> {
    let [x, y, z] = triple(expr)?;
    Some([literal_value(x)?, literal_value(y)?, literal_value(z)?])
}

/// Et fritt punkt i rommet, som kan dras.
pub(crate) fn is_free_point(definition: &Definition) -> bool {
    matches!(definition, Definition::Expression(e) if literal_point(e).is_some())
}

/// Uttrykket for et fritt punkt.
pub(crate) fn point_expr([x, y, z]: [f64; 3]) -> Result<Expr, GeoError> {
    Ok(Expr::Tuple(vec![literal(x)?, literal(y)?, literal(z)?]))
}

impl Construction {
    /// Kan objektet dras i rommet?
    pub fn is_free_point3(&self, id: ObjectId) -> bool {
        self.get(id).is_some_and(|o| !o.style.look.fixed && is_free_point(&o.definition))
    }

    /// Flytt et fritt punkt i rommet. Legg hele bevegelsen i en gruppe for ett angresteg.
    pub fn drag_point3(&mut self, id: ObjectId, to: [f64; 3]) -> Result<(), GeoError> {
        if !to.iter().all(|v| v.is_finite()) {
            return Err(GeoError::InvalidDefinition(msg!("geo.finite")));
        }
        if !self.is_free_point3(id) {
            return Err(GeoError::NotDraggable);
        }
        let expr = point_expr(to)?;
        self.edit(|state| {
            state.get_mut(id)?.definition = Definition::Expression(expr);
            state.recompute(&[id]);
            Ok(())
        })
    }
}
