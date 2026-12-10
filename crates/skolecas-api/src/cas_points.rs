//! Eksakte punkter for punktene en kommando lager: `Skjæring(a, b)`, `Nullpunkt(f)` og
//! `Ekstremalpunkt(f)`.
//!
//! Grafikken finner punktene numerisk (`f64`) og endres ikke her. CAS-raden viser dem eksakt når
//! motoren kan det: likningene til kurvene settes opp fra definisjonene, motoren løser systemet
//! (`skolecas_cas::solve`), og de eksakte løsningene (uttrykk, ikke tekst) kobles til objektene ved
//! at koordinatene stemmer numerisk. Hver løsning vurderes for seg: en som ikke er eksakt, mangler
//! bare i svaret og punktet får ≈. Faller motoren ut, eller står det desimaltall i likningene
//! (svaret skrives da med desimaler, som i andre CAS-rader), finnes ingen eksakt verdi.
//!
//! Kurver som får en likning: funksjoner (navngitte eller skrevet inn), likninger i `x` og `y`
//! (`y = 2x + 1`, `x^2 + y^2 = 4`), og `Sirkel(M, r)`, `Sirkel(M, P)` og `Linje(P, Q)`. Punktene i
//! de to siste leses fra definisjonene (`A := (1/3, 1)`), ikke fra flyttallene på objektet; et punkt
//! uten skrevet par av koordinater (`Midtpunkt(A, B)`) gir ingen likning. Alt annet (en sirkel
//! gjennom tre punkter, en tangent) har ingen eksakt likning her og gir ≈. I gradmodus leses alt som
//! er skrevet (likninger, koordinater, radius) i grader, slik funksjonsoppslaget gjør.
//!
//! Koblingen mellom løsning og punkt er forsiktig ([`link`]): to løsninger som ikke kan skilles som
//! `f64`, eller ligger for tett på hverandre eller på en numerisk løsning, gir ≈.
//!
//! Oppslaget for visningen har et kort tidsbudsjett ([`LOOKUP_LIMIT`]). Går det ut, står ≈ nå, og
//! oppslaget prøves på nytt først etter [`RETRY_AFTER`]: utløpet sier noe om maskinlasten, ikke om
//! likningene, så det huskes ikke som et endelig «ingen eksakt verdi».

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use skolecas_cas::{CasError, Solution};
use skolecas_expr::commands::{self, CasOp, Op};
use skolecas_expr::{BinaryOp, Expr};
use skolecas_geo::symbolic::{self, Lookup};
use skolecas_geo::{Construction, GeoObject, ObjectId, ObjectKind, angles};

use crate::cas_rows;

/// Hvor lenge motoren får på ett oppslag for visningen. Svaret er pynt på det grafikken allerede
/// har funnet, så et tungt system gir heller ≈ enn en rad som henger.
const LOOKUP_LIMIT: Duration = Duration::from_millis(200);

/// Hvor lenge et utløp gjelder før oppslaget prøves på nytt. En lesing som prøver, venter høyst
/// [`LOOKUP_LIMIT`]; en rad som leses ofte, betaler det altså høyst én gang per periode. Tiden
/// (og ikke dokumentets revisjon) er valgt fordi likningene er nøkkelen: en ny revisjon som ikke
/// endrer dem, gir samme utløp, og en som endrer dem, gir en ny nøkkel uten utløp.
const RETRY_AFTER: Duration = Duration::from_secs(10);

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
    let Some(query) = query(&cx, kind, args) else { return Found::default() };
    if query.equations.iter().any(skolecas_cas::has_decimal) {
        return Found::default();
    }
    let branches = lookup_cached(cache(), &query, c.degrees(), LOOKUP_LIMIT, Instant::now());
    let mut points: Vec<Exact> = Vec::new();
    let mut others = Vec::new();
    for b in branches {
        if !b.exact {
            others.push(b.at);
        } else if !points.iter().any(|p| p.value == Expr::Tuple(vec![b.x.clone(), b.y.clone()])) {
            points.push(Exact { value: Expr::Tuple(vec![b.x, b.y]), at: b.at });
        }
    }
    let located: Vec<(ObjectId, (f64, f64))> =
        objects.iter().filter_map(|o| o.value.as_point().map(|p| (o.id, (p.x, p.y)))).collect();
    let linked = link(&points, &others, &located);
    Found { points, linked }
}

/// Kobler objektene til løsningene. Et objekt hører til den nærmeste eksakte løsningen når den
/// ligger innenfor avrundingen til `f64` pluss `1e-6` (ikke relativt til størrelsen, som ved
/// koordinater rundt `1e8` ville latt en feil verdi slippe gjennom), og høyst en fjerdedel av
/// avstanden til nærmeste andre gren, eksakt eller numerisk. To grener som ikke kan skilles
/// (avstand null) gir ≈ for begge. Er to objekter på den samme løsningen, er det en dobbeltrot, og
/// begge får den.
fn link(
    points: &[Exact],
    others: &[(f64, f64)],
    objects: &[(ObjectId, (f64, f64))],
) -> HashMap<ObjectId, usize> {
    let distance = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
    let mut linked = HashMap::new();
    for &(id, here) in objects {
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
            .map(|(_, e)| e.at)
            .chain(others.iter().copied())
            .map(|b| distance(b, points[i].at))
            .fold(f64::INFINITY, f64::min);
        let scale = 1.0 + here.0.abs().max(here.1.abs());
        let rounding = 1e-6 + 8.0 * f64::EPSILON * scale;
        if gap > 0.0 && nearest <= rounding.min(gap / 4.0) {
            linked.insert(id, i);
        }
    }
    linked
}

/// En løsning av systemet: koordinatene, hvor de ligger, og om de er eksakte uten desimaltall og
/// betingelser.
#[derive(Clone)]
struct Branch {
    x: Expr,
    y: Expr,
    at: (f64, f64),
    exact: bool,
}

/// Likningene i `x` og `y` som skal løses. Ekstremalpunktene har `f'(x) = 0` som andre likning; den
/// deriveres først i oppslaget, så derivasjonen også har tidsgrensen og bufferen.
struct Query {
    equations: Vec<Expr>,
    derive: Option<Expr>,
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

fn query(cx: &Ctx, kind: Kind, args: &[Expr]) -> Option<Query> {
    match kind {
        Kind::Intersection => Some(Query {
            equations: vec![curve(cx, args.first()?)?, curve(cx, args.get(1)?)?],
            derive: None,
        }),
        Kind::Roots | Kind::Extremum => {
            // Funksjonen som `y = f(x)`; rotene har `y = 0`, ekstremalpunktene `f'(x) = 0`.
            let function = curve(cx, args.first()?)?;
            let Expr::Equation { lhs, rhs: body } = &function else { return None };
            if !matches!(&**lhs, Expr::Symbol(y) if y == "y")
                || body.free_symbols().iter().any(|s| s != "x")
            {
                return None;
            }
            Some(match kind {
                Kind::Roots => Query {
                    equations: vec![
                        function.clone(),
                        Expr::equation(Expr::symbol("y"), Expr::int(0)),
                    ],
                    derive: None,
                },
                _ => Query { derive: Some((**body).clone()), equations: vec![function.clone()] },
            })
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

/// Uttrykket slik motoren skal regne det: det som er skrevet i gradmodus leses i grader (motoren
/// regner i radianer, som for funksjoner), og definisjonene settes inn.
fn read(cx: &Ctx, e: &Expr) -> Option<Expr> {
    let written = if cx.c.degrees() { angles::radian_form(e) } else { e.clone() };
    symbolic::expand(&written, cx.lookup).ok()
}

/// En kurve skrevet som likning, eller som uttrykk i `x` (`y = uttrykk`).
fn written_curve(cx: &Ctx, e: &Expr) -> Option<Expr> {
    let e = read(cx, e)?;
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
    Some((read(cx, x)?, read(cx, y)?))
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
            let r = read(cx, r)?;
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

/// Det som er husket om et oppslag.
enum Entry {
    Done(Vec<Branch>),
    /// Tiden gikk ut (eller regnestykket var for stort) ved dette tidspunktet.
    Expired(Instant),
}

#[derive(Default)]
struct Cache(Mutex<HashMap<String, Entry>>);

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(Cache::default)
}

/// Grenene til systemet, fra bufferen når de er regnet ut. Et utløp gir ingen grener (≈) nå, og
/// prøves ikke på nytt før [`RETRY_AFTER`] er gått. Løsningen avhenger bare av likningene, og
/// raden leses mange ganger.
fn lookup_cached(
    cache: &Cache,
    query: &Query,
    degrees: bool,
    limit: Duration,
    now: Instant,
) -> Vec<Branch> {
    let key = format!("{degrees}{:?}{:?}", query.equations, query.derive);
    match cache.0.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
        Some(Entry::Done(branches)) => return branches.clone(),
        Some(Entry::Expired(at)) if now.saturating_duration_since(*at) < RETRY_AFTER => {
            return Vec::new();
        }
        _ => {}
    }
    let (entry, branches) = match run(query, limit) {
        Ok(branches) => (Entry::Done(branches.clone()), branches),
        Err(Expired) => (Entry::Expired(now), Vec::new()),
    };
    let mut map = cache.0.lock().unwrap_or_else(PoisonError::into_inner);
    if map.len() >= 256 {
        map.clear();
    }
    map.insert(key, entry);
    branches
}

/// Tiden gikk ut, eller regnestykket var for stort.
struct Expired;

fn run(query: &Query, limit: Duration) -> Result<Vec<Branch>, Expired> {
    skolecas_cas::with_time_limit(limit, || {
        let mut equations = query.equations.clone();
        if let Some(body) = &query.derive {
            match skolecas_cas::derivative(body, "x", 1) {
                Ok(d) => equations.push(Expr::equation(d, Expr::int(0))),
                Err(CasError::TooLarge) => return Err(Expired),
                Err(_) => return Ok(Vec::new()),
            }
        }
        let vars = ["x".to_owned(), "y".to_owned()];
        match skolecas_cas::solve(&Expr::List(equations), &vars) {
            Ok(solutions) => Ok(solutions.iter().filter_map(branch).collect()),
            Err(CasError::TooLarge) => Err(Expired),
            // Finner motoren ingenting, er det ingen eksakte punkter.
            Err(_) => Ok(Vec::new()),
        }
    })
}

fn branch(solution: &Solution) -> Option<Branch> {
    let Solution::Values { values, exact, conditions } = solution else { return None };
    let find = |name: &str| values.iter().find(|(v, _)| v == name).map(|(_, e)| e.clone());
    let (x, y) = (find("x")?, find("y")?);
    let at = (number(&x)?, number(&y)?);
    let plain = *exact
        && conditions.is_empty()
        && !skolecas_cas::has_decimal(&x)
        && !skolecas_cas::has_decimal(&y);
    Some(Branch { x, y, at, exact: plain })
}

fn number(e: &Expr) -> Option<f64> {
    skolecas_expr::eval_f64(e, &skolecas_expr::EmptyEnv).ok().filter(|v| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exact(x: f64, y: f64) -> Exact {
        Exact { value: Expr::Tuple(vec![Expr::int(0), Expr::int(0)]), at: (x, y) }
    }

    /// F2: løsninger som ikke kan skilles som `f64` gir ingen kobling.
    #[test]
    fn solutions_equal_in_f64_are_not_linked() {
        let points = [exact(1e14, 0.0), exact(1e14, 0.0)];
        let objects = [(ObjectId(1), (1e14, 0.0)), (ObjectId(2), (1e14, 0.0))];
        assert!(link(&points, &[], &objects).is_empty());
    }

    /// F2: en numerisk løsning teller med når avstanden til nærmeste gren regnes.
    #[test]
    fn a_numeric_branch_close_by_makes_the_link_ambiguous() {
        let points = [exact(0.0, 0.0)];
        let objects = [(ObjectId(1), (3e-8, 0.0))];
        assert_eq!(link(&points, &[], &objects).len(), 1);
        assert!(link(&points, &[(6e-8, 0.0)], &objects).is_empty());
    }

    /// F11: toleransen følger ikke størrelsen på koordinatene (ca. 100 ved `1e8`).
    #[test]
    fn the_tolerance_does_not_grow_with_the_coordinates() {
        let points = [exact(1e8, 0.0)];
        assert_eq!(link(&points, &[], &[(ObjectId(1), (1e8 + 1e-7, 0.0))]).len(), 1);
        assert!(link(&points, &[], &[(ObjectId(1), (1e8 + 1.0, 0.0))]).is_empty());
    }

    /// F9: et utløp huskes ikke som endelig. Det gir ≈ nå, venter ut perioden og prøves så på nytt.
    #[test]
    fn an_expiry_is_retried_after_a_while_and_not_before() {
        let cache = Cache::default();
        let system = parse_system("{x^2 + y^2 = 4, y = x}");
        let t0 = Instant::now();
        // Grensen null: tiden går ut.
        assert!(lookup_cached(&cache, &system, false, Duration::ZERO, t0).is_empty());
        // Før perioden er gått, prøves det ikke igjen, selv med rikelig tid.
        let soon = t0 + RETRY_AFTER / 2;
        assert!(lookup_cached(&cache, &system, false, Duration::from_secs(5), soon).is_empty());
        // Etterpå prøves det, og svaret huskes.
        let later = t0 + RETRY_AFTER + Duration::from_secs(1);
        let found = lookup_cached(&cache, &system, false, Duration::from_secs(5), later);
        assert_eq!(found.len(), 2);
        assert!(lookup_cached(&cache, &system, false, Duration::ZERO, later).len() == 2);
    }

    /// F6: derivasjonen til `Ekstremalpunkt` hører til oppslaget (grensen og bufferen).
    #[test]
    fn the_derivative_is_part_of_the_lookup() {
        let cache = Cache::default();
        let body = skolecas_expr::parse("x^3 - 3*x").unwrap();
        let system = Query {
            equations: vec![Expr::equation(Expr::symbol("y"), body.clone())],
            derive: Some(body),
        };
        let found = lookup_cached(&cache, &system, false, Duration::from_secs(5), Instant::now());
        assert_eq!(found.iter().filter(|b| b.exact).count(), 2);
    }

    fn parse_system(text: &str) -> Query {
        let Expr::List(equations) = skolecas_expr::parse(text).unwrap() else { panic!("{text}") };
        Query { equations, derive: None }
    }
}
