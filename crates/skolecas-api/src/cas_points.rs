//! Eksakte punkter for punktene en kommando lager: `Skjæring(a, b)`, `Nullpunkt(f)` og
//! `Ekstremalpunkt(f)`.
//!
//! Grafikken finner punktene numerisk (`f64`) og endres ikke her. CAS-raden viser dem eksakt når
//! motoren kan det: likningene til kurvene settes opp fra definisjonene, motoren løser systemet
//! (`skolecas_cas::solve`), og de eksakte løsningene (uttrykk, ikke tekst) kobles til objektene
//! ved at koordinatene stemmer numerisk. Faller motoren ut, gir ikke-eksakte tall, eller står det
//! desimaltall i likningene (svaret skrives da med desimaler, som i andre CAS-rader), finnes
//! ingen eksakt verdi, og raden viser det numeriske svaret med ≈.
//!
//! Kurver som får en likning: funksjoner (navngitte eller skrevet inn), likninger i `x` og `y`
//! (`y = 2x + 1`, `x^2 + y^2 = 4`), og `Sirkel(M, r)`, `Sirkel(M, P)` og `Linje(P, Q)` med
//! punkter som har eksakte koordinater. Alt annet (en sirkel gjennom tre punkter, en tangent)
//! har ingen eksakt likning her og gir ≈.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use skolecas_cas::Solution;
use skolecas_expr::commands::{self, CasOp, Op};
use skolecas_expr::{BinaryOp, Expr};
use skolecas_geo::symbolic::{self, Lookup};
use skolecas_geo::{Construction, GeoObject, ObjectKind};

use crate::cas_rows;

/// Et eksakt punkt fra motoren, og hvor det ligger.
pub(crate) struct Exact {
    pub value: Expr,
    at: (f64, f64),
}

/// De eksakte punktene kommandoen bak `main` gir. Tomt når `main` ikke er laget av en av
/// kommandoene over, eller motoren ikke gir eksakte svar.
pub(crate) fn solutions(c: &Construction, main: &GeoObject) -> Vec<Exact> {
    let Ok(definition) = c.definition_expr(main.id) else { return Vec::new() };
    let Some(Expr::Call { name, args }) = cas_rows::value_of(&definition, &main.name) else {
        return Vec::new();
    };
    let Some(kind) = command_kind(name) else { return Vec::new() };
    let lookup = symbolic::lookup(c);
    let Some(equations) = equations(c, &lookup, kind, args) else { return Vec::new() };
    if equations.iter().any(skolecas_cas::has_decimal) {
        return Vec::new();
    }
    solve(equations)
        .into_iter()
        .filter_map(|(x, y)| {
            let at = (number(&x)?, number(&y)?);
            Some(Exact { value: Expr::Tuple(vec![x, y]), at })
        })
        .collect()
}

/// Det eksakte punktet som ligger der `o` ligger.
pub(crate) fn at<'a>(found: &'a [Exact], o: &GeoObject) -> Option<&'a Exact> {
    let p = o.value.as_point()?;
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-6 * (1.0 + a.abs().max(b.abs()));
    found.iter().find(|e| near(e.at.0, p.x) && near(e.at.1, p.y))
}

#[derive(Clone, Copy)]
enum Kind {
    Intersection,
    Roots,
    Extremum,
}

fn command_kind(name: &str) -> Option<Kind> {
    commands::named(name).find_map(|r| match r.op {
        Op::Construction { tag: "Intersection" | "GraphIntersection", .. } => {
            Some(Kind::Intersection)
        }
        Op::Cas(CasOp::Roots) | Op::Construction { tag: "Root", .. } => Some(Kind::Roots),
        Op::Cas(CasOp::Extremum) | Op::Construction { tag: "Extremum", .. } => Some(Kind::Extremum),
        _ => None,
    })
}

fn equations(
    c: &Construction,
    lookup: &dyn Lookup,
    kind: Kind,
    args: &[Expr],
) -> Option<Vec<Expr>> {
    match kind {
        Kind::Intersection => {
            Some(vec![curve(c, lookup, args.first()?)?, curve(c, lookup, args.get(1)?)?])
        }
        Kind::Roots | Kind::Extremum => {
            // Funksjonen som `y = f(x)`; rotene har `y = 0`, ekstremalpunktene `f'(x) = 0`.
            let function = curve(c, lookup, args.first()?)?;
            let Expr::Equation { lhs, rhs: body } = &function else { return None };
            if !matches!(&**lhs, Expr::Symbol(y) if y == "y")
                || body.free_symbols().iter().any(|s| s != "x")
            {
                return None;
            }
            let second = if matches!(kind, Kind::Roots) {
                Expr::equation(Expr::symbol("y"), Expr::int(0))
            } else {
                Expr::equation(skolecas_cas::derivative(body, "x", 1).ok()?, Expr::int(0))
            };
            Some(vec![function, second])
        }
    }
}

/// Likningen i `x` og `y` til kurven `arg` står for.
fn curve(c: &Construction, lookup: &dyn Lookup, arg: &Expr) -> Option<Expr> {
    let object = match arg {
        Expr::Symbol(name) => Some(c.get(c.find(name)?)?),
        _ => None,
    };
    match object {
        Some(o) => object_curve(c, lookup, o),
        None => written_curve(lookup, arg),
    }
}

/// En kurve skrevet som likning, eller som uttrykk i `x` (`y = uttrykk`).
fn written_curve(lookup: &dyn Lookup, e: &Expr) -> Option<Expr> {
    let e = symbolic::expand(e, lookup).ok()?;
    let allowed =
        |e: &Expr, names: &[&str]| e.free_symbols().iter().all(|s| names.contains(&s.as_str()));
    match e {
        Expr::Equation { .. } if allowed(&e, &["x", "y"]) => Some(e),
        other if !matches!(other, Expr::Equation { .. }) && allowed(&other, &["x"]) => {
            Some(Expr::equation(Expr::symbol("y"), other))
        }
        _ => None,
    }
}

fn object_curve(c: &Construction, lookup: &dyn Lookup, o: &GeoObject) -> Option<Expr> {
    let x = Expr::symbol("x");
    if o.kind == ObjectKind::Function {
        return written_curve(lookup, &Expr::call(o.name.clone(), vec![x]));
    }
    let definition = c.definition_expr(o.id).ok()?;
    let value = cas_rows::value_of(&definition, &o.name).unwrap_or(&definition);
    match value {
        Expr::Equation { .. } => written_curve(lookup, value),
        Expr::Call { name, args } => constructed_curve(lookup, name, args),
        _ => None,
    }
}

/// Likningen til `Sirkel(M, r)`, `Sirkel(M, P)` og `Linje(P, Q)`.
fn constructed_curve(lookup: &dyn Lookup, name: &str, args: &[Expr]) -> Option<Expr> {
    // `Sirkel` er flere konstruksjoner; den som passer argumentene, gir likningen.
    commands::named(name)
        .filter_map(|r| match r.op {
            Op::Construction { tag, .. } => Some(tag),
            _ => None,
        })
        .find_map(|tag| curve_of(lookup, tag, args))
}

fn curve_of(lookup: &dyn Lookup, tag: &str, args: &[Expr]) -> Option<Expr> {
    let point = |e: &Expr| match symbolic::expand(e, lookup).ok()? {
        Expr::Tuple(v) if v.len() == 2 => Some((v[0].clone(), v[1].clone())),
        _ => None,
    };
    let (x, y) = (Expr::symbol("x"), Expr::symbol("y"));
    let sub = |a: Expr, b: Expr| Expr::binary(BinaryOp::Sub, a, b);
    let mul = |a: Expr, b: Expr| Expr::binary(BinaryOp::Mul, a, b);
    let square = |a: Expr| Expr::binary(BinaryOp::Pow, a, Expr::int(2));
    let add = |a: Expr, b: Expr| Expr::binary(BinaryOp::Add, a, b);
    match (tag, args) {
        ("CircleCenterRadius", [center, r]) => {
            let (cx, cy) = point(center)?;
            let r = symbolic::expand(r, lookup).ok()?;
            if matches!(r, Expr::Tuple(_)) {
                return None;
            }
            let lhs = add(square(sub(x, cx)), square(sub(y, cy)));
            Some(Expr::equation(lhs, square(r)))
        }
        ("CircleCenterPoint", [center, on]) => {
            let ((cx, cy), (px, py)) = (point(center)?, point(on)?);
            let lhs = add(square(sub(x, cx.clone())), square(sub(y, cy.clone())));
            Some(Expr::equation(lhs, add(square(sub(px, cx)), square(sub(py, cy)))))
        }
        ("LineThrough", [p, q]) => {
            let ((x1, y1), (x2, y2)) = (point(p)?, point(q)?);
            let lhs = mul(sub(y, y1.clone()), sub(x2.clone(), x1.clone()));
            Some(Expr::equation(lhs, mul(sub(x, x1), sub(y2, y1))))
        }
        _ => None,
    }
}

/// Løsningene `(x, y)` av systemet, når alle er eksakte. Svaret huskes: løsningen avhenger bare av
/// likningene, og raden leses mange ganger.
fn solve(equations: Vec<Expr>) -> Vec<(Expr, Expr)> {
    type Memo = Mutex<HashMap<String, Vec<(Expr, Expr)>>>;
    static MEMO: OnceLock<Memo> = OnceLock::new();
    let key = format!("{equations:?}");
    let memo = MEMO.get_or_init(Mutex::default);
    if let Some(found) = memo.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
        return found.clone();
    }
    let answer = run(&equations);
    let mut memo = memo.lock().unwrap_or_else(PoisonError::into_inner);
    if memo.len() >= 256 {
        memo.clear();
    }
    memo.insert(key, answer.clone());
    answer
}

fn run(equations: &[Expr]) -> Vec<(Expr, Expr)> {
    let vars = ["x".to_owned(), "y".to_owned()];
    let Ok(solutions) = skolecas_cas::solve(&Expr::List(equations.to_vec()), &vars) else {
        return Vec::new();
    };
    let mut points = Vec::new();
    for solution in &solutions {
        let Solution::Values { values, exact: true, conditions } = solution else {
            return Vec::new();
        };
        let find = |name: &str| values.iter().find(|(v, _)| v == name).map(|(_, e)| e.clone());
        let (Some(x), Some(y)) = (find("x"), find("y")) else { return Vec::new() };
        if !conditions.is_empty() || skolecas_cas::has_decimal(&x) || skolecas_cas::has_decimal(&y)
        {
            return Vec::new();
        }
        points.push((x, y));
    }
    points
}

fn number(e: &Expr) -> Option<f64> {
    skolecas_expr::eval_f64(e, &skolecas_expr::EmptyEnv).ok().filter(|v| v.is_finite())
}
