//! Eksakte punkter for punktene en kommando lager: `Skjæring(a, b)`, `Nullpunkt(f)` og
//! `Ekstremalpunkt(f)`.
//!
//! Grafikken finner punktene numerisk (`f64`) og endres ikke her. CAS-raden viser dem eksakt når
//! motoren kan det: likningene til kurvene settes opp fra definisjonene, motoren løser systemet
//! (`skolecas_cas::solve`), og de eksakte løsningene (uttrykk, ikke tekst) kobles én til én til
//! objektene ved at koordinatene stemmer numerisk. Hver løsning vurderes for seg: en som ikke er
//! eksakt, mangler bare i svaret og punktet får ≈. Faller motoren ut, eller står det desimaltall i
//! likningene (svaret skrives da med desimaler, som i andre CAS-rader), finnes ingen eksakt verdi.
//!
//! Kurver som får en likning: funksjoner (navngitte eller skrevet inn), likninger i `x` og `y`
//! (`y = 2x + 1`, `x^2 + y^2 = 4`), og `Sirkel(M, r)`, `Sirkel(M, P)` og `Linje(P, Q)`. Punktene i
//! de to siste leses fra definisjonene (`A := (1/3, 1)`), ikke fra flyttallene på objektet; et punkt
//! uten skrevet par av koordinater (`Midtpunkt(A, B)`) gir ingen likning. Alt annet (en sirkel
//! gjennom tre punkter, en tangent) har ingen eksakt likning her og gir ≈. I gradmodus leses skrevne
//! likninger i grader, slik funksjonsoppslaget gjør.
//!
//! Oppslaget for visningen har et kort tidsbudsjett ([`LOOKUP_LIMIT`]); går det ut, gis ≈, og
//! utfallet huskes så raden ikke prøver på nytt hver gang den leses.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use skolecas_cas::Solution;
use skolecas_expr::commands::{self, CasOp, Op};
use skolecas_expr::{BinaryOp, Expr};
use skolecas_geo::symbolic::{self, Lookup};
use skolecas_geo::{Construction, GeoObject, ObjectId, ObjectKind, angles};

use crate::cas_rows;

/// Hvor lenge motoren får på ett oppslag for visningen. Svaret er pynt på det grafikken allerede
/// har funnet, så et tungt system gir heller ≈ enn en rad som henger.
const LOOKUP_LIMIT: Duration = Duration::from_millis(200);

/// Et eksakt punkt fra motoren, og hvor det ligger.
pub(crate) struct Exact {
    pub value: Expr,
    at: (f64, f64),
}

/// De eksakte punktene en kommando gir, og hvilket objekt hvert av dem hører til.
#[derive(Default)]
pub(crate) struct Found {
    points: Vec<Exact>,
    linked: HashMap<ObjectId, usize>,
}

impl Found {
    /// Det eksakte punktet som hører til `o`, når koblingen er entydig.
    pub(crate) fn at(&self, o: &GeoObject) -> Option<&Exact> {
        self.points.get(*self.linked.get(&o.id)?)
    }
}

/// De eksakte punktene kommandoen bak `main` gir, koblet til `objects`. Tomt når `main` ikke er
/// laget av en av kommandoene over, eller motoren ikke gir eksakte svar.
pub(crate) fn solutions(c: &Construction, main: &GeoObject, objects: &[&GeoObject]) -> Found {
    let Ok(definition) = c.definition_expr(main.id) else { return Found::default() };
    let Some(Expr::Call { name, args }) = cas_rows::value_of(&definition, &main.name) else {
        return Found::default();
    };
    let Some(kind) = command_kind(name) else { return Found::default() };
    let lookup = symbolic::lookup(c);
    let cx = Ctx { c, lookup: &lookup };
    let Some(equations) = equations(&cx, kind, args) else { return Found::default() };
    if equations.iter().any(skolecas_cas::has_decimal) {
        return Found::default();
    }
    let mut points: Vec<Exact> = Vec::new();
    for (x, y) in solve(equations, c.degrees()) {
        let (Some(a), Some(b)) = (number(&x), number(&y)) else { continue };
        let value = Expr::Tuple(vec![x, y]);
        if !points.iter().any(|p| p.value == value) {
            points.push(Exact { value, at: (a, b) });
        }
    }
    let linked = link(&points, objects);
    Found { points, linked }
}

/// Kobler objektene til løsningene én til én. Et objekt hører til den nærmeste løsningen når den
/// ligger innenfor `1e-6` av størrelsen på koordinatene, og aldri lenger unna enn en fjerdedel av
/// avstanden til nærmeste andre løsning. Er to objekter om samme løsning, eller ligger løsningene
/// for tett til å skilles, blir koblingen utelatt og punktet viser ≈.
fn link(points: &[Exact], objects: &[&GeoObject]) -> HashMap<ObjectId, usize> {
    let distance = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
    let mut claimed: HashMap<usize, Vec<ObjectId>> = HashMap::new();
    for o in objects {
        let Some(p) = o.value.as_point() else { continue };
        let here = (p.x, p.y);
        let Some((i, nearest)) = points
            .iter()
            .enumerate()
            .map(|(i, e)| (i, distance(e.at, here)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
        else {
            continue;
        };
        let gap = points
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, e)| distance(e.at, points[i].at))
            .fold(f64::INFINITY, f64::min);
        let scale = 1.0 + here.0.abs().max(here.1.abs());
        if nearest <= (1e-6 * scale).min(gap / 4.0) {
            claimed.entry(i).or_default().push(o.id);
        }
    }
    claimed
        .into_iter()
        .filter_map(|(i, owners)| match owners[..] {
            [only] => Some((only, i)),
            _ => None,
        })
        .collect()
}

/// Det vi trenger fra konstruksjonen for å lese likninger.
struct Ctx<'a> {
    c: &'a Construction,
    lookup: &'a dyn Lookup,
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

fn equations(cx: &Ctx, kind: Kind, args: &[Expr]) -> Option<Vec<Expr>> {
    match kind {
        Kind::Intersection => Some(vec![curve(cx, args.first()?)?, curve(cx, args.get(1)?)?]),
        Kind::Roots | Kind::Extremum => {
            // Funksjonen som `y = f(x)`; rotene har `y = 0`, ekstremalpunktene `f'(x) = 0`.
            let function = curve(cx, args.first()?)?;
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
fn curve(cx: &Ctx, arg: &Expr) -> Option<Expr> {
    let object = match arg {
        Expr::Symbol(name) => Some(cx.c.get(cx.c.find(name)?)?),
        _ => None,
    };
    match object {
        Some(o) => object_curve(cx, o),
        None => written_curve(cx, arg),
    }
}

/// En kurve skrevet som likning, eller som uttrykk i `x` (`y = uttrykk`).
fn written_curve(cx: &Ctx, e: &Expr) -> Option<Expr> {
    // Motoren regner i radianer; det som er skrevet i gradmodus, leses i grader (som for funksjoner).
    let written = if cx.c.degrees() { angles::radian_form(e) } else { e.clone() };
    let e = symbolic::expand(&written, cx.lookup).ok()?;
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

fn object_curve(cx: &Ctx, o: &GeoObject) -> Option<Expr> {
    let x = Expr::symbol("x");
    if o.kind == ObjectKind::Function {
        return written_curve(cx, &Expr::call(o.name.clone(), vec![x]));
    }
    let definition = cx.c.definition_expr(o.id).ok()?;
    let value = cas_rows::value_of(&definition, &o.name).unwrap_or(&definition);
    match value {
        Expr::Equation { .. } => written_curve(cx, value),
        Expr::Call { name, args } => constructed_curve(cx, name, args),
        _ => None,
    }
}

/// Likningen til `Sirkel(M, r)`, `Sirkel(M, P)` og `Linje(P, Q)`.
fn constructed_curve(cx: &Ctx, name: &str, args: &[Expr]) -> Option<Expr> {
    // `Sirkel` er flere konstruksjoner; den som passer argumentene, gir likningen.
    commands::named(name)
        .filter_map(|r| match r.op {
            Op::Construction { tag, .. } => Some(tag),
            _ => None,
        })
        .find_map(|tag| curve_of(cx, tag, args))
}

/// Koordinatene til et punkt slik det er skrevet: et par `(a, b)`, eller navnet på et punkt som er
/// definert som et par. Alt annet (et punkt laget av en kommando, eller et fritt punkt vi bare
/// kjenner som flyttall) gir `None`: da finnes ingen eksakt likning.
fn point(cx: &Ctx, e: &Expr) -> Option<(Expr, Expr)> {
    let written = match e {
        Expr::Symbol(name) => {
            let o = cx.c.get(cx.c.find(name)?)?;
            if o.kind != ObjectKind::Point {
                return None;
            }
            let definition = cx.c.definition_expr(o.id).ok()?;
            cas_rows::value_of(&definition, &o.name).unwrap_or(&definition).clone()
        }
        other => other.clone(),
    };
    let Expr::Tuple(parts) = written else { return None };
    let [x, y] = &parts[..] else { return None };
    let expand = |e: &Expr| symbolic::expand(e, cx.lookup).ok();
    Some((expand(x)?, expand(y)?))
}

fn curve_of(cx: &Ctx, tag: &str, args: &[Expr]) -> Option<Expr> {
    let (x, y) = (Expr::symbol("x"), Expr::symbol("y"));
    let sub = |a: Expr, b: Expr| Expr::binary(BinaryOp::Sub, a, b);
    let mul = |a: Expr, b: Expr| Expr::binary(BinaryOp::Mul, a, b);
    let square = |a: Expr| Expr::binary(BinaryOp::Pow, a, Expr::int(2));
    let add = |a: Expr, b: Expr| Expr::binary(BinaryOp::Add, a, b);
    match (tag, args) {
        ("CircleCenterRadius", [center, r]) => {
            let (cx_, cy) = point(cx, center)?;
            let r = symbolic::expand(r, cx.lookup).ok()?;
            if matches!(r, Expr::Tuple(_)) {
                return None;
            }
            let lhs = add(square(sub(x, cx_)), square(sub(y, cy)));
            Some(Expr::equation(lhs, square(r)))
        }
        ("CircleCenterPoint", [center, on]) => {
            let ((mx, my), (px, py)) = (point(cx, center)?, point(cx, on)?);
            let lhs = add(square(sub(x, mx.clone())), square(sub(y, my.clone())));
            Some(Expr::equation(lhs, add(square(sub(px, mx)), square(sub(py, my)))))
        }
        ("LineThrough", [p, q]) => {
            let ((x1, y1), (x2, y2)) = (point(cx, p)?, point(cx, q)?);
            let lhs = mul(sub(y, y1.clone()), sub(x2.clone(), x1.clone()));
            Some(Expr::equation(lhs, mul(sub(x, x1), sub(y2, y1))))
        }
        _ => None,
    }
}

/// Løsningene `(x, y)` av systemet som er eksakte, hver vurdert for seg. Svaret huskes, også at
/// tiden gikk ut: løsningen avhenger bare av likningene, og raden leses mange ganger.
fn solve(equations: Vec<Expr>, degrees: bool) -> Vec<(Expr, Expr)> {
    type Memo = Mutex<HashMap<String, Vec<(Expr, Expr)>>>;
    static MEMO: OnceLock<Memo> = OnceLock::new();
    let key = format!("{degrees}{equations:?}");
    let memo = MEMO.get_or_init(Mutex::default);
    if let Some(found) = memo.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
        return found.clone();
    }
    let answer = skolecas_cas::with_time_limit(LOOKUP_LIMIT, || run(&equations));
    let mut memo = memo.lock().unwrap_or_else(PoisonError::into_inner);
    if memo.len() >= 256 {
        memo.clear();
    }
    memo.insert(key, answer.clone());
    answer
}

fn run(equations: &[Expr]) -> Vec<(Expr, Expr)> {
    let vars = ["x".to_owned(), "y".to_owned()];
    // Går tiden ut eller finner motoren ingenting, er det ingen eksakte punkter.
    let Ok(solutions) = skolecas_cas::solve(&Expr::List(equations.to_vec()), &vars) else {
        return Vec::new();
    };
    solutions
        .iter()
        .filter_map(|solution| {
            let Solution::Values { values, exact: true, conditions } = solution else {
                return None;
            };
            let find = |name: &str| values.iter().find(|(v, _)| v == name).map(|(_, e)| e.clone());
            let (x, y) = (find("x")?, find("y")?);
            let plain = conditions.is_empty()
                && !skolecas_cas::has_decimal(&x)
                && !skolecas_cas::has_decimal(&y);
            plain.then_some((x, y))
        })
        .collect()
}

fn number(e: &Expr) -> Option<f64> {
    skolecas_expr::eval_f64(e, &skolecas_expr::EmptyEnv).ok().filter(|v| v.is_finite())
}
