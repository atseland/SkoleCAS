//! Vektorer som tupler: `(1, 2, 3) + 2 (0, 1, 0)`, `abs((3, 4))`, `Skalarprodukt(u, v)`.
//!
//! Et vektoruttrykk **senkes til komponentform** før det går til motoren: tuppelaritmetikk og
//! vektorkommandoer på tupler skrives om til tupler og tall (`abs(u)` blir `sqrt(u₁² + u₂² + …)`).
//! Resten av motoren trenger dermed ikke kjenne vektorer; svar som er tupler regnes komponentvis
//! av [`crate::map_parts`] og av [`componentwise`]. Gjennomgangen er n-dimensjonal, så den dekker
//! både plan og rom. Geometrien (`skolecas-geo`) har sin egen vektorregning for navngitte
//! punkter og vektorer i tegningen; her gjelder bare tupler skrevet rett ut.
//!
//! Tupler som ikke inngår i regning (et punkt i `Tangent`, variabellisten i `Løs`) røres ikke.

use skolecas_expr::commands::{self, MeasureOp, Op, SpaceOp, VectorOp};
use skolecas_expr::msg;
use skolecas_expr::{BinaryOp, Expr, UnaryOp};

use crate::error::{Result, invalid};

/// Skriv om vektorregning på tupler til komponenter, nedenfra og opp. Uttrykk uten vektorregning
/// er uendret.
pub fn lower(expr: &Expr) -> Result<Expr> {
    let inner = expr.try_map_children(lower)?;
    node(inner)
}

/// Senk argumentene til en kommando, og skriv en likning mellom vektorer som ett likningssystem
/// når kommandoen skal løse den.
pub(crate) fn prepare(solving: bool, args: &[Expr]) -> Result<Vec<Expr>> {
    let mut out = args.iter().map(lower).collect::<Result<Vec<_>>>()?;
    if solving && let Some(first) = out.first_mut() {
        *first = equations(first)?;
    }
    Ok(out)
}

/// Bruk `f` på hver komponent når uttrykket (eller funksjonsdefinisjonen) er en tuppel.
pub(crate) fn componentwise(
    parts: Option<&[Expr]>,
    f: &dyn Fn(&Expr) -> Result<Expr>,
) -> Option<Result<Expr>> {
    parts.map(|p| p.iter().map(f).collect::<Result<_>>().map(Expr::Tuple))
}

/// `u = v` mellom tupler av samme lengde er én likning per komponent.
fn equations(expr: &Expr) -> Result<Expr> {
    Ok(match expr {
        Expr::Equation { lhs, rhs } => match (&**lhs, &**rhs) {
            (Expr::Tuple(a), Expr::Tuple(b)) => {
                same_length(a, b)?;
                Expr::List(
                    a.iter().zip(b).map(|(x, y)| Expr::equation(x.clone(), y.clone())).collect(),
                )
            }
            _ => expr.clone(),
        },
        Expr::List(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                match equations(item)? {
                    Expr::List(parts) if matches!(item, Expr::Equation { .. }) => out.extend(parts),
                    other => out.push(other),
                }
            }
            Expr::List(out)
        }
        other => other.clone(),
    })
}

fn same_length(a: &[Expr], b: &[Expr]) -> Result<()> {
    if a.len() == b.len() { Ok(()) } else { invalid(msg!("cas.vectorDimension")) }
}

/// Et tall, i motsetning til en tuppel, liste, matrise eller likning.
fn is_scalar(e: &Expr) -> bool {
    !matches!(
        e,
        Expr::Tuple(_)
            | Expr::List(_)
            | Expr::Matrix(_)
            | Expr::Text(_)
            | Expr::Equation { .. }
            | Expr::Relation { .. }
            | Expr::Interval { .. }
            | Expr::Assign { .. }
    )
}

fn bin(op: BinaryOp, a: &Expr, b: &Expr) -> Expr {
    Expr::binary(op, a.clone(), b.clone())
}

/// Summen av leddene som et balansert tre.
fn sum(terms: Vec<Expr>) -> Expr {
    let mut terms = terms;
    while terms.len() > 1 {
        let mut next = Vec::with_capacity(terms.len().div_ceil(2));
        let mut rest = terms.into_iter();
        while let Some(a) = rest.next() {
            next.push(match rest.next() {
                Some(b) => Expr::binary(BinaryOp::Add, a, b),
                None => a,
            });
        }
        terms = next;
    }
    terms.pop().unwrap_or_else(|| Expr::int(0))
}

fn dot(a: &[Expr], b: &[Expr]) -> Expr {
    sum(a.iter().zip(b).map(|(x, y)| bin(BinaryOp::Mul, x, y)).collect())
}

fn norm(v: &[Expr]) -> Expr {
    Expr::call("sqrt", vec![dot(v, v)])
}

fn difference(a: &[Expr], b: &[Expr]) -> Vec<Expr> {
    a.iter().zip(b).map(|(x, y)| bin(BinaryOp::Sub, x, y)).collect()
}

/// `a × b` i rommet.
fn cross(a: &[Expr], b: &[Expr]) -> Vec<Expr> {
    let term = |i: usize, j: usize| {
        bin(BinaryOp::Sub, &bin(BinaryOp::Mul, &a[i], &b[j]), &bin(BinaryOp::Mul, &a[j], &b[i]))
    };
    vec![term(1, 2), term(2, 0), term(0, 1)]
}

/// Arealet av en mangekant gitt ved hjørnene (plan eller i rommet): halve lengden av
/// vektorarealet `Σ pᵢ × pᵢ₊₁`.
fn polygon_area(points: &[&[Expr]]) -> Expr {
    let dimension = points[0].len();
    let lift = |p: &[Expr]| -> Vec<Expr> {
        let mut v = p.to_vec();
        v.resize(3, Expr::int(0));
        v
    };
    let mut total: Vec<Vec<Expr>> = vec![Vec::new(); 3];
    for (i, p) in points.iter().enumerate() {
        let q = points[(i + 1) % points.len()];
        for (k, c) in cross(&lift(p), &lift(q)).into_iter().enumerate() {
            total[k].push(c);
        }
    }
    let vector: Vec<Expr> = total.into_iter().map(sum).collect();
    // I planet er bare den siste komponenten med.
    let length =
        if dimension == 2 { Expr::call("abs", vec![vector[2].clone()]) } else { norm(&vector) };
    bin(BinaryOp::Div, &length, &Expr::int(2))
}

fn tuple(e: &Expr) -> Option<&[Expr]> {
    match e {
        Expr::Tuple(v) if v.len() >= 2 => Some(v),
        _ => None,
    }
}

fn node(e: Expr) -> Result<Expr> {
    let lowered = match &e {
        Expr::Unary { op: UnaryOp::Neg, expr } => {
            tuple(expr).map(|v| Expr::Tuple(v.iter().cloned().map(Expr::negate).collect()))
        }
        Expr::Binary { op, lhs, rhs } => binary(*op, lhs, rhs)?,
        Expr::Call { name, args } => call(name, args)?,
        _ => None,
    };
    Ok(lowered.unwrap_or(e))
}

fn binary(op: BinaryOp, lhs: &Expr, rhs: &Expr) -> Result<Option<Expr>> {
    Ok(match (op, tuple(lhs), tuple(rhs)) {
        // Kryssprodukt: i rommet en vektor, i planet determinanten (z-komponenten).
        (BinaryOp::Cross, Some(a), Some(b)) => match (a.len(), b.len()) {
            (3, 3) => Some(Expr::Tuple(cross(a, b))),
            (2, 2) => Some(bin(
                BinaryOp::Sub,
                &bin(BinaryOp::Mul, &a[0], &b[1]),
                &bin(BinaryOp::Mul, &a[1], &b[0]),
            )),
            _ => return invalid(msg!("cas.vectorDimension")),
        },
        // `a × b` uten to vektorer er vanlig gange.
        (BinaryOp::Cross, ..) => {
            binary(BinaryOp::Mul, lhs, rhs)?.or_else(|| Some(bin(BinaryOp::Mul, lhs, rhs)))
        }
        (BinaryOp::Add | BinaryOp::Sub, Some(a), Some(b)) => {
            same_length(a, b)?;
            Some(Expr::Tuple(a.iter().zip(b).map(|(x, y)| bin(op, x, y)).collect()))
        }
        (BinaryOp::Mul, Some(a), Some(b)) => {
            same_length(a, b)?;
            Some(dot(a, b))
        }
        (BinaryOp::Mul, Some(a), None) if is_scalar(rhs) => {
            Some(Expr::Tuple(a.iter().map(|x| bin(op, x, rhs)).collect()))
        }
        (BinaryOp::Mul, None, Some(b)) if is_scalar(lhs) => {
            Some(Expr::Tuple(b.iter().map(|y| bin(op, lhs, y)).collect()))
        }
        (BinaryOp::Div, Some(a), None) if is_scalar(rhs) => {
            Some(Expr::Tuple(a.iter().map(|x| bin(op, x, rhs)).collect()))
        }
        // `v²` er `v · v`.
        (BinaryOp::Pow, Some(a), None) if *rhs == Expr::int(2) => Some(dot(a, a)),
        _ => None,
    })
}

fn is_op(name: &str, op: Op) -> bool {
    commands::named(name).any(|c| c.op == op)
}

fn call(name: &str, args: &[Expr]) -> Result<Option<Expr>> {
    let tuples: Option<Vec<&[Expr]>> = args.iter().map(tuple).collect();
    let (is_abs, is) = (name == "abs", |op| is_op(name, op));
    Ok(match (tuples.as_deref(), args) {
        (Some([v]), _) if is_abs || is(Op::Measure(MeasureOp::Length)) => Some(norm(v)),
        (Some([a, b]), _) if is(Op::Measure(MeasureOp::Dot)) => {
            same_length(a, b)?;
            Some(dot(a, b))
        }
        (Some([a, b]), _) if is(Op::Measure(MeasureOp::Distance)) => {
            same_length(a, b)?;
            Some(norm(&difference(a, b)))
        }
        // `Vektor(A, B)`: fra A til B.
        (Some([a, b]), _) if is(Op::Vector(VectorOp::Position)) => {
            same_length(a, b)?;
            Some(Expr::Tuple(difference(b, a)))
        }
        (Some([v]), _) if is(Op::Vector(VectorOp::Unit)) => {
            let length = norm(v);
            Some(Expr::Tuple(v.iter().map(|x| bin(BinaryOp::Div, x, &length)).collect()))
        }
        (Some([a, b]), _) if is(Op::Vector(VectorOp::Projection)) => {
            same_length(a, b)?;
            let k = bin(BinaryOp::Div, &dot(a, b), &dot(b, b));
            Some(Expr::Tuple(b.iter().map(|y| bin(BinaryOp::Mul, &k, y)).collect()))
        }
        // Vinkelen mellom to romvektorer i `[0, π]`; vinkler i planet regner geometrien.
        (Some([a, b]), _) if is(Op::Measure(MeasureOp::Angle)) && a.len() == 3 && b.len() == 3 => {
            let across = norm(&cross(a, b));
            Some(Expr::call("atan2", vec![across, dot(a, b)]))
        }
        // `Areal(Mangekant(A, B, C, …))`.
        (None, [Expr::Call { name: inner, args: corners }])
            if is(Op::Measure(MeasureOp::Area)) && is_op(inner, Op::Space(SpaceOp::Polygon)) =>
        {
            let points: Option<Vec<&[Expr]>> = corners.iter().map(tuple).collect();
            match points {
                Some(p)
                    if p.len() >= 3 && p.iter().all(|q| q.len() == p[0].len() && q.len() <= 3) =>
                {
                    Some(polygon_area(&p))
                }
                _ => None,
            }
        }
        _ => None,
    })
}
