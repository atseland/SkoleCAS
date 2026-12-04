//! Vektorregning i planet: `u + v`, `2u`, `u·v`, `|u|`, `A + u`, `Projeksjon(u, v)`,
//! `Enhetsvektor(u)` og `Vektor((1, 2))`.
//!
//! Et vektoruttrykk **skrives om til komponentuttrykk** med målefunksjonene `x(…)` og `y(…)`:
//! `u·v` blir `x(u) x(v) + y(u) y(v)`. Utregningen skjer dermed i den ene felles evaluatoren, og
//! avhengigheter, navnebytte og lagring (av uttrykket slik det er skrevet) følger av seg selv.
//! Differansen av to punkter er en vektor, et punkt pluss en vektor er et punkt, og vektorer som
//! regnes ut tegnes fra origo.

use skolecas_expr::Message;
use skolecas_expr::msg;
use std::borrow::Cow;
use std::collections::BTreeSet;

use skolecas_cas as cas;
use skolecas_expr::commands::{self, MeasureOp, Op, Owner};
use skolecas_expr::{BinaryOp, Constant, EmptyEnv, Expr, UnaryOp, eval_f64};

use crate::command;
use crate::construction::State;
use crate::expression::{self, Checked, GeoEnv};
use crate::symbolic::StateLookup;
use crate::{GeoError, GeoValue, ObjectKind, Point2, lists};

use skolecas_expr::commands::VectorOp as Function;

fn function(name: &str, count: usize) -> Option<Function> {
    let row = commands::find(Owner::Vector, name)?;
    match row.op {
        Op::Vector(function) if row.arity.accepts(count) => Some(function),
        _ => None,
    }
}

/// Navnet på en vektorfunksjon som gir en vektor ut fra vektorer: `Projeksjon`, `Enhetsvektor`.
pub(crate) fn gives_vector(name: &str) -> bool {
    commands::find(Owner::Vector, name)
        .is_some_and(|row| matches!(row.op, Op::Vector(Function::Projection | Function::Unit)))
}

/// Er dette et kall av en vektorfunksjon i planet? Et objekt med samme navn går foran, og
/// romkommandoene tar vektorene i rommet.
pub(crate) fn is_call(state: &State, name: &str, args: &[Expr]) -> bool {
    function(name, args.len()).is_some()
        && state.by_name(name).is_err()
        && command::reaches(Owner::Vector, state, name, args)
}

/// `Vektor(A, B)` skrevet inne i et regnestykke.
fn is_between(state: &State, name: &str, args: &[Expr]) -> bool {
    commands::named(name).any(|c| c.op == Op::Vector(Function::Position))
        && args.len() == 2
        && command::reaches(Owner::Vector, state, name, args)
        && args.iter().all(|a| pairish(state, a))
}

/// Står uttrykket for et tallpar: et punkt eller en vektor?
fn pairish(state: &State, expr: &Expr) -> bool {
    match expr {
        Expr::Symbol(s) => {
            state.by_name(s).is_ok_and(|o| matches!(o.kind, ObjectKind::Point | ObjectKind::Vector))
        }
        Expr::Tuple(v) => v.len() == 2,
        Expr::Unary { op: UnaryOp::Neg, expr } => pairish(state, expr),
        Expr::Binary { op, lhs, rhs } => match op {
            BinaryOp::Add | BinaryOp::Sub => pairish(state, lhs) || pairish(state, rhs),
            BinaryOp::Mul => pairish(state, lhs) != pairish(state, rhs),
            BinaryOp::Div => pairish(state, lhs),
            _ => false,
        },
        Expr::Call { name, args } => {
            is_call(state, name, args)
                || is_between(state, name, args)
                || lists::claims(name, args, &StateLookup(state)) == Some(lists::Op::Element)
                    && matches!(
                        lists::static_kind(state, expr),
                        Some(ObjectKind::Point | ObjectKind::Vector)
                    )
        }
        _ => false,
    }
}

/// Er selve noden en vektoroperasjon?
pub(crate) fn is_operation(state: &State, expr: &Expr) -> bool {
    match expr {
        Expr::Unary { op: UnaryOp::Neg, expr } => pairish(state, expr),
        Expr::Binary { op, lhs, rhs } => {
            !matches!(op, BinaryOp::And | BinaryOp::Or)
                && (pairish(state, lhs) || pairish(state, rhs))
        }
        Expr::Call { name, args } => {
            is_call(state, name, args)
                || name == "abs" && matches!(args.as_slice(), [a] if pairish(state, a))
        }
        _ => false,
    }
}

/// Inneholder uttrykket en vektoroperasjon? Argumentene til målefunksjoner og listekommandoer er
/// objekter og lister, og regnes ikke om her.
fn involves(state: &State, expr: &Expr) -> bool {
    if is_operation(state, expr) {
        return true;
    }
    match expr {
        Expr::Call { name, args }
            if expression::is_hook(name)
                || lists::claims(name, args, &StateLookup(state)).is_some() =>
        {
            false
        }
        Expr::Assign { .. } => false,
        other => other.children().into_iter().any(|c| involves(state, c)),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sort {
    Vector,
    Point,
    /// Et tallpar skrevet rett ut; det retter seg etter det andre leddet.
    Written,
}

enum Low {
    Scalar(Expr),
    Pair(Expr, Expr, Sort),
}

fn invalid(message: Message) -> GeoError {
    GeoError::InvalidExpression(message)
}

fn bin(op: BinaryOp, a: Expr, b: Expr) -> Expr {
    Expr::binary(op, a, b)
}

fn dot(a: &Expr, b: &Expr, c: &Expr, d: &Expr) -> Expr {
    bin(
        BinaryOp::Add,
        bin(BinaryOp::Mul, a.clone(), c.clone()),
        bin(BinaryOp::Mul, b.clone(), d.clone()),
    )
}

fn norm(x: &Expr, y: &Expr) -> Expr {
    Expr::call("sqrt", vec![dot(x, y, x, y)])
}

fn combine(op: BinaryOp, a: Sort, b: Sort) -> Sort {
    use Sort::{Point, Vector, Written};
    match (op, a, b) {
        (_, Written, Written) => Written,
        (BinaryOp::Add, Point, _) | (BinaryOp::Add, _, Point) => Point,
        (BinaryOp::Add, ..) => Vector,
        (_, Point, Point) => Vector,
        (_, Point, _) => Point,
        _ => Vector,
    }
}

fn pair(state: &State, expr: &Expr) -> Result<(Expr, Expr), GeoError> {
    match lower(state, expr)? {
        Low::Pair(x, y, _) => Ok((x, y)),
        Low::Scalar(_) => Err(invalid(msg!("geo.vectorRequired"))),
    }
}

fn number(state: &State, expr: &Expr) -> Result<Expr, GeoError> {
    match lower(state, expr)? {
        Low::Scalar(e) => Ok(e),
        Low::Pair(..) => Err(invalid(msg!("geo.vectorNotNumber"))),
    }
}

/// Uttrykket skrevet med komponenter.
fn lower(state: &State, expr: &Expr) -> Result<Low, GeoError> {
    let component = |axis: &str| Expr::call(axis, vec![expr.clone()]);
    Ok(match expr {
        Expr::Symbol(s) => match state.by_name(s).map(|o| o.kind) {
            Ok(ObjectKind::Vector) => Low::Pair(component("x"), component("y"), Sort::Vector),
            Ok(ObjectKind::Point) => Low::Pair(component("x"), component("y"), Sort::Point),
            _ => Low::Scalar(expr.clone()),
        },
        Expr::Tuple(v) if v.len() == 2 => {
            Low::Pair(number(state, &v[0])?, number(state, &v[1])?, Sort::Written)
        }
        Expr::Unary { op, expr: inner } => match lower(state, inner)? {
            Low::Scalar(e) => Low::Scalar(Expr::unary(*op, e)),
            Low::Pair(x, y, sort) if *op == UnaryOp::Neg => {
                Low::Pair(Expr::negate(x), Expr::negate(y), sort)
            }
            Low::Pair(..) => return Err(invalid(msg!("geo.notWithVector"))),
        },
        Expr::Binary { op, lhs, rhs } => match (*op, lower(state, lhs)?, lower(state, rhs)?) {
            (op, Low::Scalar(a), Low::Scalar(b)) => Low::Scalar(bin(op, a, b)),
            (op @ (BinaryOp::Add | BinaryOp::Sub), Low::Pair(a, b, s), Low::Pair(c, d, t)) => {
                Low::Pair(bin(op, a, c), bin(op, b, d), combine(op, s, t))
            }
            (BinaryOp::Add | BinaryOp::Sub, ..) => {
                return Err(invalid(msg!("geo.scalarPlusVector")));
            }
            (BinaryOp::Mul, Low::Pair(a, b, _), Low::Pair(c, d, _)) => {
                Low::Scalar(dot(&a, &b, &c, &d))
            }
            (BinaryOp::Mul, Low::Scalar(k), Low::Pair(x, y, s)) => {
                Low::Pair(bin(BinaryOp::Mul, k.clone(), x), bin(BinaryOp::Mul, k, y), s)
            }
            (op @ (BinaryOp::Mul | BinaryOp::Div), Low::Pair(x, y, s), Low::Scalar(k)) => {
                Low::Pair(bin(op, x, k.clone()), bin(op, y, k), s)
            }
            (BinaryOp::Pow, Low::Pair(x, y, _), Low::Scalar(k)) if k == Expr::int(2) => {
                Low::Scalar(dot(&x, &y, &x, &y))
            }
            _ => return Err(invalid(msg!("geo.notWithVector"))),
        },
        Expr::Call { name, args } if name == "abs" && args.len() == 1 => {
            Low::Scalar(match lower(state, &args[0])? {
                Low::Scalar(e) => Expr::call("abs", vec![e]),
                Low::Pair(x, y, _) => norm(&x, &y),
            })
        }
        Expr::Call { name, args } if is_call(state, name, args) => {
            let (x, y) = pair(state, &args[0])?;
            match function(name, args.len()) {
                Some(Function::Projection) => {
                    let (c, d) = pair(state, &args[1])?;
                    let k = bin(BinaryOp::Div, dot(&x, &y, &c, &d), dot(&c, &d, &c, &d));
                    Low::Pair(
                        bin(BinaryOp::Mul, k.clone(), c),
                        bin(BinaryOp::Mul, k, d),
                        Sort::Vector,
                    )
                }
                Some(Function::Unit) => {
                    let length = norm(&x, &y);
                    Low::Pair(
                        bin(BinaryOp::Div, x, length.clone()),
                        bin(BinaryOp::Div, y, length),
                        Sort::Vector,
                    )
                }
                _ => Low::Pair(x, y, Sort::Vector),
            }
        }
        Expr::Call { name, args } if is_between(state, name, args) => {
            let ((a, b), (c, d)) = (pair(state, &args[0])?, pair(state, &args[1])?);
            Low::Pair(bin(BinaryOp::Sub, c, a), bin(BinaryOp::Sub, d, b), Sort::Vector)
        }
        Expr::Call { .. } if pairish(state, expr) => {
            Low::Pair(component("x"), component("y"), Sort::Point)
        }
        Expr::Call { name, args }
            if !expression::is_hook(name)
                && lists::claims(name, args, &StateLookup(state)).is_none() =>
        {
            let args = args.iter().map(|a| number(state, a)).collect::<Result<_, _>>()?;
            Low::Scalar(Expr::call(name.clone(), args))
        }
        Expr::Relation { op, lhs, rhs } => {
            Low::Scalar(Expr::relation(*op, number(state, lhs)?, number(state, rhs)?))
        }
        other => Low::Scalar(other.clone()),
    })
}

/// Skal hele definisjonen tolkes som vektorregning?
fn claims(state: &State, expr: &Expr) -> bool {
    match expr {
        Expr::Symbol(_) => pairish(state, expr),
        Expr::Unary { .. } | Expr::Binary { .. } | Expr::Call { .. } => involves(state, expr),
        _ => false,
    }
}

/// Typesjekk et regnestykke med vektorer. `None` når uttrykket ikke har noen.
pub(crate) fn check(state: &State, expr: &Expr) -> Option<Result<Checked, GeoError>> {
    if !claims(state, expr) {
        return None;
    }
    let check = || {
        let mut parents = BTreeSet::new();
        let kind = match lower(state, expr)? {
            Low::Scalar(e) => {
                expression::walk(state, &e, &[], &mut parents)?;
                ObjectKind::Number
            }
            Low::Pair(x, y, sort) => {
                expression::walk(state, &x, &[], &mut parents)?;
                expression::walk(state, &y, &[], &mut parents)?;
                if sort == Sort::Vector { ObjectKind::Vector } else { ObjectKind::Point }
            }
        };
        Ok(Checked { kind, parents: parents.into_iter().collect() })
    };
    Some(check())
}

/// Verdien når regnestykket gir et punkt eller en vektor; `None` ellers.
pub(crate) fn value(state: &State, expr: &Expr) -> Option<GeoValue> {
    if !claims(state, expr) {
        return None;
    }
    let Ok(Low::Pair(x, y, sort)) = lower(state, expr) else { return None };
    let env = GeoEnv::new(state);
    let eval = |e: &Expr| eval_f64(e, &env).unwrap_or(f64::NAN);
    let p = Point2::new(eval(&x), eval(&y));
    Some(
        if sort == Sort::Vector {
            GeoValue::Vector { start: Point2::new(0.0, 0.0), end: p }
        } else {
            GeoValue::Point(p)
        }
        .finite(),
    )
}

/// Et tallutttrykk klart for evaluatoren: vektorregningen skrevet ut i komponenter.
pub(crate) fn scalar<'a>(state: &State, expr: &'a Expr) -> Cow<'a, Expr> {
    if involves(state, expr)
        && let Ok(Low::Scalar(e)) = lower(state, expr)
    {
        return Cow::Owned(e);
    }
    Cow::Borrowed(expr)
}

/// Typesjekk en vektoroperasjon der det skal stå et tall; gir det omskrevne uttrykket.
pub(crate) fn as_number(state: &State, expr: &Expr) -> Option<Result<Expr, GeoError>> {
    is_operation(state, expr).then(|| number(state, expr))
}

/// Regning med tallpar skrevet rett ut (`(1, 2) + (3, 4)`, `|(3, 4)|`), for den symbolske
/// motoren. `None` når uttrykket ikke er slik regning.
pub(crate) fn literal_arithmetic(expr: &Expr) -> Option<Expr> {
    let state = State::default();
    if !is_operation(&state, expr) {
        return None;
    }
    Some(match lower(&state, expr).ok()? {
        Low::Scalar(e) => e,
        Low::Pair(x, y, _) => Expr::Tuple(vec![x, y]),
    })
}

impl crate::Construction {
    /// Tallutttrykket med vektorregningen skrevet ut i komponenter, for den eksakte visningen.
    pub fn scalar_form<'a>(&self, expr: &'a Expr) -> Cow<'a, Expr> {
        scalar(&self.state, expr)
    }
}

/// Er dette `Vinkel` av tallpar skrevet rett ut? Den regner den symbolske motoren eksakt, i
/// radianer, så i gradmodus regnes den om som de andre funksjonene som gir en vinkel.
pub(crate) fn is_literal_angle(name: &str, args: &[Expr]) -> bool {
    commands::named(name).any(|c| c.op == Op::Measure(MeasureOp::Angle))
        && matches!(args.len(), 2 | 3)
        && args.iter().all(|a| matches!(a, Expr::Tuple(v) if v.len() == 2))
}

/// Vinkelen mellom to vektorer (i `[0, π]`), eller for tre punkter vinkelen ved det midterste,
/// mot urviseren fra det første til det siste (i `[0, 2π⟩`), slik geometrien måler dem. `None` når
/// omløpsretningen til tre punkter ikke kan avgjøres.
pub(crate) fn literal_angle(args: &[Expr]) -> Option<Expr> {
    let pairs: Vec<(&Expr, &Expr)> = args
        .iter()
        .map(|a| match a {
            Expr::Tuple(v) if v.len() == 2 => Some((&v[0], &v[1])),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let from = |vertex: (&Expr, &Expr), p: (&Expr, &Expr)| {
        let difference = |a: &Expr, b: &Expr| bin(BinaryOp::Sub, a.clone(), b.clone());
        (difference(p.0, vertex.0), difference(p.1, vertex.1))
    };
    let ((a, b), (c, d)) = match pairs.as_slice() {
        [u, v] => ((u.0.clone(), u.1.clone()), (v.0.clone(), v.1.clone())),
        [first, vertex, last] => (from(*vertex, *first), from(*vertex, *last)),
        _ => return None,
    };
    let vanishes =
        |x: &Expr, y: &Expr| cas::simplify(&dot(x, y, x, y)).is_ok_and(|n| n == Expr::int(0));
    if vanishes(&a, &b) || vanishes(&c, &d) {
        // Nullvektoren har ingen retning.
        return Some(bin(BinaryOp::Div, Expr::int(0), Expr::int(0)));
    }
    let along = dot(&a, &b, &c, &d);
    let across = bin(BinaryOp::Sub, bin(BinaryOp::Mul, a, d), bin(BinaryOp::Mul, b, c));
    let atan2 = |y: Expr| Expr::call("atan2", vec![y, along.clone()]);
    if pairs.len() == 2 {
        return Some(atan2(Expr::call("abs", vec![across])));
    }
    let turn = cas::simplify(&atan2(across)).ok()?;
    Some(if eval_f64(&turn, &EmptyEnv).ok()? < 0.0 {
        let full = bin(BinaryOp::Mul, Expr::int(2), Expr::Constant(Constant::Pi));
        bin(BinaryOp::Add, turn, full)
    } else {
        turn
    })
}

/// Vektorkommandoene på tallpar skrevet rett ut, for den symbolske motoren.
pub(crate) fn literal(name: &str, args: &[Expr]) -> Option<Expr> {
    let pair = |e: &Expr| match e {
        Expr::Tuple(v) if v.len() == 2 => Some((v[0].clone(), v[1].clone())),
        _ => None,
    };
    let dot_product = commands::named(name).any(|c| c.op == Op::Measure(MeasureOp::Dot));
    match args {
        [a, b] if dot_product => {
            let ((a, b), (c, d)) = (pair(a)?, pair(b)?);
            Some(dot(&a, &b, &c, &d))
        }
        _ => {
            let (x, y) = pair(args.first()?)?;
            Some(match function(name, args.len())? {
                Function::Projection => {
                    let (c, d) = pair(&args[1])?;
                    let k = bin(BinaryOp::Div, dot(&x, &y, &c, &d), dot(&c, &d, &c, &d));
                    Expr::Tuple(vec![bin(BinaryOp::Mul, k.clone(), c), bin(BinaryOp::Mul, k, d)])
                }
                Function::Unit => {
                    let length = norm(&x, &y);
                    Expr::Tuple(vec![
                        bin(BinaryOp::Div, x, length.clone()),
                        bin(BinaryOp::Div, y, length),
                    ])
                }
                Function::Position => return None,
            })
        }
    }
}
