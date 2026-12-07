//! Grafer `y = f(x)`, kurver og områder: numerikken kommer fra `skolecas-num`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use skolecas_expr::domain::{self, Bounds};
use skolecas_expr::{BinaryOp, BindVar, Env, Expr, eval_f64};
use skolecas_num::{
    Viewport, extrema_checked, implicit_curve, roots_checked, sample_function, sample_parametric,
};

use crate::construction::{GeoObject, State};
use crate::expression::{self, GeoEnv};
use crate::geom::{self, Linear, Point2};
use crate::search::{self, DEFAULT_RANGE, WHOLE_LINE};
use crate::{Definition, GeoValue, ObjectId, ObjectKind};

/// Rutebredden i piksler når implisitte kurver spores.
const IMPLICIT_CELL_PX: f64 = 4.0;
/// Prøver når avstanden til en parameterkurve anslås.
const CURVE_PROBES: u32 = 800;

/// Noe som gir `y` for hver `x`.
enum Graph<'a> {
    Body { body: &'a Expr, var: &'a str, domain: Option<Bounds> },
    Straight { slope: f64, intercept: f64 },
}

impl Graph<'_> {
    fn at(&self, env: &GeoEnv<'_>, x: f64) -> f64 {
        match self {
            Graph::Body { domain, .. }
                if domain.as_ref().is_some_and(|d| d.admits(x, env) == Some(false)) =>
            {
                f64::NAN
            }
            _ => self.formula(env, x),
        }
    }

    /// Verdien uten hensyn til definisjonsmengden. Søk går over den og siler etterpå, så et åpent
    /// endepunkt ikke gjør at søket mister verdien like ved.
    fn formula(&self, env: &GeoEnv<'_>, x: f64) -> f64 {
        match self {
            Graph::Body { body, var, .. } => {
                eval_f64(body, &BindVar { name: var, value: x, parent: env }).unwrap_or(f64::NAN)
            }
            Graph::Straight { slope, intercept } => slope * x + intercept,
        }
    }
}

/// Uttrykket og variabelen bak en graf, uavhengig av gjeldende verdier.
fn body(object: &GeoObject) -> Option<(&Expr, &str)> {
    let expr = object.effective_expr()?;
    match (object.kind, expr) {
        (ObjectKind::Function, Expr::Assign { params: Some(params), value, .. }) => {
            match params.as_slice() {
                [var] => Some((&**value, var.as_str())),
                _ => None,
            }
        }
        (ObjectKind::Equation, _) => expression::explicit_graph(expr).map(|g| (g, "x")),
        _ => None,
    }
}

/// Definisjonsmengden brukeren ga funksjonen, lest som grenser.
fn bounds_of(object: &GeoObject) -> Option<Bounds> {
    let Expr::Assign { params: Some(params), domain: Some(domain), .. } =
        object.effective_expr()?
    else {
        return None;
    };
    domain::bounds(domain, params.first()?).ok()
}

/// Søkeområdet `[from, to]` innskrenket til definisjonsmengden. `None` når de ikke overlapper.
fn within_domain(g: &Graph<'_>, env: &GeoEnv<'_>, from: f64, to: f64) -> Option<(f64, f64)> {
    let Graph::Body { domain: Some(d), .. } = g else { return Some((from, to)) };
    let end = |b: &Option<domain::Bound>| {
        b.as_ref().and_then(|b| eval_f64(&b.value, env).ok()).filter(|v| v.is_finite())
    };
    let (lo, hi) =
        (end(&d.lower).map_or(from, |v| v.max(from)), end(&d.upper).map_or(to, |v| v.min(to)));
    (lo <= hi).then_some((lo, hi))
}

/// Punktene som ligger i definisjonsmengden (et åpent endepunkt er ikke med).
fn keep_inside(g: &Graph<'_>, env: &GeoEnv<'_>, points: Vec<Point2>) -> Vec<Point2> {
    match g {
        Graph::Body { domain: Some(d), .. } => {
            points.into_iter().filter(|p| d.admits(p.x, env) != Some(false)).collect()
        }
        _ => points,
    }
}

/// Kan objektet leses som en graf? Rette linjer regnes med; loddrette gir udefinerte punkter.
pub(crate) fn is_graph(object: &GeoObject) -> bool {
    object.kind == ObjectKind::Line || body(object).is_some()
}

/// Kan objektet inngå i en skjæring med en graf?
pub(crate) fn meets_graphs(object: &GeoObject) -> bool {
    is_graph(object) || object.kind.is_intersectable()
}

fn graph(state: &State, id: ObjectId) -> Option<Graph<'_>> {
    let object = state.objects.get(&id)?;
    if !object.value.is_defined() {
        return None;
    }
    if let GeoValue::Line(l) = &object.value {
        return (l.b != 0.0).then(|| Graph::Straight { slope: -l.a / l.b, intercept: -l.c / l.b });
    }
    body(object).map(|(body, var)| Graph::Body { body, var, domain: bounds_of(object) })
}

/// En vilkårlig Rust-funksjon sett som et uttrykk, så numerikken kan brukes på den.
struct Closure<'a>(&'a dyn Fn(f64) -> f64);

impl Env for Closure<'_> {
    fn var(&self, _name: &str) -> Option<f64> {
        None
    }

    fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
        match args {
            [x] if name == PROBE => Some((self.0)(*x)),
            _ => None,
        }
    }
}

const PROBE: &str = "__f";

fn probe() -> Expr {
    Expr::call(PROBE, vec![Expr::symbol("x")])
}

fn zeros(f: &dyn Fn(f64) -> f64, from: f64, to: f64) -> Vec<f64> {
    let found = roots_checked(&probe(), "x", &Closure(f), from, to);
    if !found.complete {
        note_incomplete();
    }
    found.points
}

thread_local! {
    /// Antall numeriske søk så langt som ikke kunne se alle løsningene.
    static INCOMPLETE: Cell<u64> = const { Cell::new(0) };
}

fn note_incomplete() {
    INCOMPLETE.set(INCOMPLETE.get().wrapping_add(1));
}

/// Kjør `run`, og si om et numerisk søk underveis meldte at det kan mangle løsninger. Kan nøstes.
pub(crate) fn watching<T>(run: impl FnOnce() -> T) -> (T, bool) {
    let before = INCOMPLETE.get();
    let result = run();
    (result, INCOMPLETE.get() != before)
}

/// Et søk på en graf: slaget, grafene og intervallet.
type Search = (u8, ObjectId, Option<ObjectId>, u64, u64);

/// Punktene et søk fant, og om det meldte at det kan mangle noen.
type Answer = (Vec<Point2>, bool);

thread_local! {
    /// Svarene i den omregningen som pågår, ellers `None`.
    static FOUND: RefCell<Option<HashMap<Search, Answer>>> = const { RefCell::new(None) };
}

/// Mens denne lever, deler punktene på samme graf søket: `Ekstremalpunkt(f)` lager ett punkt per
/// løsning, og hvert av dem ville ellers søkt gjennom hele intervallet. Gjelder bare én omregning
/// i avhengighetsrekkefølge, der en graf ikke endres etter at punktene på den er begynt.
pub(crate) struct SharedSearches {
    outermost: bool,
}

impl SharedSearches {
    pub fn begin() -> Self {
        let outermost = FOUND.with_borrow_mut(|f| {
            let first = f.is_none();
            f.get_or_insert_default();
            first
        });
        SharedSearches { outermost }
    }
}

impl Drop for SharedSearches {
    fn drop(&mut self) {
        if self.outermost {
            FOUND.set(None);
        }
    }
}

/// Mens denne lever, huskes ingen søk. Til kladder der samme objekt får nye verdier hele tiden.
pub(crate) struct Unshared(Option<HashMap<Search, Answer>>);

impl Unshared {
    pub fn begin() -> Self {
        Unshared(FOUND.take())
    }
}

impl Drop for Unshared {
    fn drop(&mut self) {
        FOUND.set(self.0.take());
    }
}

fn shared(search: Search, find: impl FnOnce() -> Vec<Point2>) -> Vec<Point2> {
    if let Some((points, incomplete)) =
        FOUND.with_borrow(|f| f.as_ref().and_then(|f| f.get(&search).cloned()))
    {
        if incomplete {
            note_incomplete();
        }
        return points;
    }
    // Lånet slippes mens det søkes.
    let (points, incomplete) = watching(find);
    FOUND.with_borrow_mut(|f| {
        if let Some(f) = f {
            f.insert(search, (points.clone(), incomplete));
        }
    });
    points
}

/// Definisjonene av punktene en grafkommando uten intervall finner akkurat nå.
pub(crate) fn definitions(
    state: &State,
    kind: crate::command::Kind,
    ids: &[ObjectId],
    from: f64,
    to: f64,
) -> Vec<Definition> {
    use crate::command::Kind;
    let found = match (kind, ids) {
        (Kind::Roots, &[object]) => root_points(state, object, from, to).len(),
        (Kind::Extrema, &[object]) => extremum_points(state, object, from, to).len(),
        (Kind::Intersections, &[a, b]) => {
            let (a, b) = graph_first(state, a, b);
            intersections(state, a, b, from, to).len()
        }
        _ => 0,
    };
    (0..found).filter_map(|index| definition(state, kind, ids, index, (from, to))).collect()
}

fn graph_first(state: &State, a: ObjectId, b: ObjectId) -> (ObjectId, ObjectId) {
    if state.objects.get(&a).is_some_and(|o| is_graph(o)) { (a, b) } else { (b, a) }
}

/// Definisjonen av løsning nr. `index` av en grafkommando, enten den finnes akkurat nå eller ikke.
pub(crate) fn definition(
    state: &State,
    kind: crate::command::Kind,
    ids: &[ObjectId],
    index: usize,
    (from, to): (f64, f64),
) -> Option<Definition> {
    use crate::command::Kind;
    Some(match (kind, ids) {
        (Kind::Roots, &[object]) => Definition::Root { object, index, from, to },
        (Kind::Extrema, &[object]) => Definition::Extremum { object, index, from, to },
        (Kind::Intersections, &[a, b]) => {
            let (a, b) = graph_first(state, a, b);
            Definition::GraphIntersection { a, b, index, from, to }
        }
        _ => return None,
    })
}

/// Nullpunktene til grafen i `[from, to]`.
pub(crate) fn root_points(state: &State, id: ObjectId, from: f64, to: f64) -> Vec<Point2> {
    shared((0, id, None, from.to_bits(), to.to_bits()), || find_roots(state, id, from, to))
}

fn find_roots(state: &State, id: ObjectId, from: f64, to: f64) -> Vec<Point2> {
    if search::is_whole(from, to) {
        return match all_roots(state, id) {
            Some(xs) => xs.into_iter().map(|x| Point2::new(x, 0.0)).collect(),
            None => {
                let (from, to) = search_range(state, id);
                find_roots(state, id, from, to)
            }
        };
    }
    let Some(g) = graph(state, id) else { return Vec::new() };
    let env = GeoEnv::new(state);
    let Some((from, to)) = within_domain(&g, &env, from, to) else { return Vec::new() };
    let found = zeros(&|x| g.formula(&env, x), from, to);
    keep_inside(&g, &env, found.into_iter().map(|x| Point2::new(x, 0.0)).collect())
}

/// Ekstremalpunktene til grafen i `[from, to]`.
pub(crate) fn extremum_points(state: &State, id: ObjectId, from: f64, to: f64) -> Vec<Point2> {
    shared((1, id, None, from.to_bits(), to.to_bits()), || find_extrema(state, id, from, to))
}

fn find_extrema(state: &State, id: ObjectId, from: f64, to: f64) -> Vec<Point2> {
    if search::is_whole(from, to) {
        return match all_extrema(state, id) {
            Some(points) => points,
            None => {
                let (from, to) = search_range(state, id);
                find_extrema(state, id, from, to)
            }
        };
    }
    let Some(g) = graph(state, id) else { return Vec::new() };
    let env = GeoEnv::new(state);
    let Some((from, to)) = within_domain(&g, &env, from, to) else { return Vec::new() };
    let f = |x: f64| g.formula(&env, x);
    let found = extrema_checked(&probe(), "x", &Closure(&f), from, to);
    if !found.complete {
        note_incomplete();
    }
    let mut points: Vec<Point2> =
        found.points.into_iter().map(|(x, y, _)| Point2::new(x, y)).collect();
    points.extend(closed_ends(&g, &env, from, to));
    points.sort_by(|a, b| a.x.total_cmp(&b.x));
    keep_inside(&g, &env, points)
}

/// Endene av definisjonsmengden som er lukket og som funksjonen har et topp- eller bunnpunkt i:
/// verdien der er større eller mindre enn like ved innenfor. En åpen eller uendelig ende er aldri
/// et punkt. `[from, to]` er søkeområdet.
fn closed_ends(g: &Graph<'_>, env: &GeoEnv<'_>, from: f64, to: f64) -> Vec<Point2> {
    let Graph::Body { domain: Some(d), .. } = g else { return Vec::new() };
    let width = (to - from).max(1.0);
    let step = 1e-6 * width;
    let mut out = Vec::new();
    for (bound, inward) in [(&d.lower, 1.0), (&d.upper, -1.0)] {
        let Some(b) = bound.as_ref().filter(|b| b.closed) else { continue };
        let Some(x) = eval_f64(&b.value, env).ok().filter(|v| v.is_finite()) else { continue };
        if x < from || x > to {
            continue;
        }
        let (y, near) = (g.formula(env, x), g.formula(env, x + inward * step));
        if y.is_finite() && near.is_finite() && y != near {
            out.push(Point2::new(x, y));
        }
    }
    out
}

/// Området et søk uten intervall går over når ikke alle løsninger finnes symbolsk: endene av
/// definisjonsmengden der den har noen, ellers standardområdet.
fn search_range(state: &State, id: ObjectId) -> (f64, f64) {
    let env = GeoEnv::new(state);
    let end = |b: Option<&domain::Bound>, default: f64| {
        b.and_then(|b| eval_f64(&b.value, &env).ok()).filter(|v| v.is_finite()).unwrap_or(default)
    };
    match state.objects.get(&id).and_then(|o| bounds_of(o)) {
        Some(d) => (end(d.lower.as_ref(), DEFAULT_RANGE.0), end(d.upper.as_ref(), DEFAULT_RANGE.1)),
        None => DEFAULT_RANGE,
    }
}

/// Skjæringen med y-aksen.
pub(crate) fn y_intercept(state: &State, id: ObjectId) -> Option<Point2> {
    let y = graph(state, id)?.at(&GeoEnv::new(state), 0.0);
    y.is_finite().then(|| Point2::new(0.0, y))
}

/// Skjæringspunktene mellom grafen `a` og `b` (graf, rett kurve eller sirkel) i `[from, to]`,
/// sortert etter `x`.
pub(crate) fn intersections(
    state: &State,
    a: ObjectId,
    b: ObjectId,
    from: f64,
    to: f64,
) -> Vec<Point2> {
    shared((2, a, Some(b), from.to_bits(), to.to_bits()), || {
        find_intersections(state, a, b, from, to)
    })
}

/// Alle nullpunktene til grafen, eller `None` når bare et avgrenset søk er mulig. En graf som
/// ikke finnes akkurat nå, har ingen.
fn all_roots(state: &State, id: ObjectId) -> Option<Vec<f64>> {
    match graph(state, id) {
        None => Some(Vec::new()),
        Some(Graph::Straight { slope, intercept }) => {
            Some(if slope == 0.0 { Vec::new() } else { vec![-intercept / slope + 0.0] })
        }
        Some(Graph::Body { body, var, domain: None }) => {
            search::zeros(state, body, var, &GeoEnv::new(state))
        }
        // Definisjonsmengden gjør søket numerisk over det den slipper gjennom.
        Some(Graph::Body { domain: Some(_), .. }) => None,
    }
}

/// Alle topp- og bunnpunktene til grafen, som i [`all_roots`].
fn all_extrema(state: &State, id: ObjectId) -> Option<Vec<Point2>> {
    match graph(state, id) {
        Some(g @ Graph::Body { body, var, domain: None }) => {
            let env = GeoEnv::new(state);
            let xs = search::turning_points(state, body, var, &env)?;
            let points = xs.into_iter().map(|x| Point2::new(x, g.at(&env, x)));
            Some(points.filter(|p| p.is_finite()).collect())
        }
        Some(Graph::Body { domain: Some(_), .. }) => None,
        _ => Some(Vec::new()),
    }
}

/// Grafen skrevet som uttrykk i variabelen sin.
fn written<'a>(g: &Graph<'a>) -> Option<(Expr, &'a str)> {
    match *g {
        Graph::Body { body, var, .. } => Some((body.clone(), var)),
        Graph::Straight { slope, intercept } => Some((straight(slope, intercept)?, "x")),
    }
}

/// `slope·x + intercept`.
fn straight(slope: f64, intercept: f64) -> Option<Expr> {
    let number = |v| crate::construction::literal(v).ok();
    let term = Expr::binary(BinaryOp::Mul, number(slope)?, Expr::symbol("x"));
    Some(Expr::binary(BinaryOp::Add, term, number(intercept)?))
}

/// Alle `x` der de to uttrykkene er like.
fn crossings(state: &State, f: (Expr, &str), g: (Expr, &str)) -> Option<Vec<f64>> {
    let ((f, var), (g, other)) = (f, g);
    let g = match other == var {
        true => g,
        // Betyr variabelen noe annet i den andre grafen, kan de ikke skrives sammen.
        false if g.free_symbols().contains(var) => return None,
        false => crate::symbolic::rewrite(&g, &|e| {
            matches!(e, Expr::Symbol(s) if s == other).then(|| Expr::symbol(var))
        }),
    };
    let difference = Expr::binary(BinaryOp::Sub, f, g);
    search::zeros(state, &difference, var, &GeoEnv::new(state))
}

/// Alle skjæringene mellom grafen `a` og `b`, som i [`all_roots`].
fn all_intersections(state: &State, a: ObjectId, b: ObjectId) -> Option<Vec<Point2>> {
    let (Some(g), Some(other)) = (graph(state, a), state.objects.get(&b)) else {
        return Some(Vec::new());
    };
    let env = GeoEnv::new(state);
    let f = |x: f64| g.at(&env, x);
    let on_graph = |xs: Vec<f64>| {
        xs.into_iter().map(|x| Point2::new(x, f(x))).filter(|p| p.is_finite()).collect::<Vec<_>>()
    };
    if let Some(l) = other.value.as_linear() {
        let unit = match l.dir.unit() {
            // En loddrett linje møter grafen i høyst ett punkt, uansett intervall.
            Some(unit) if unit.x.abs() > geom::EPS => unit,
            _ => return Some(straight_intersections(&f, l, WHOLE_LINE.0, WHOLE_LINE.1)),
        };
        let slope = unit.y / unit.x;
        let line = straight(slope, l.origin.y - slope * l.origin.x)?;
        let xs = crossings(state, written(&g)?, (line, "x"))?;
        let on_line = |p: &Point2| l.contains_param(l.project_unbounded(*p));
        return Some(on_graph(xs).into_iter().filter(on_line).collect());
    }
    // En sirkel avgrenser søket selv.
    if other.value.as_circle().is_some() {
        return Some(find_intersections(state, a, b, WHOLE_LINE.0, WHOLE_LINE.1));
    }
    if matches!(other.value, GeoValue::Conic(_)) {
        return None;
    }
    let Some(h) = graph(state, b) else { return Some(Vec::new()) };
    crossings(state, written(&g)?, written(&h)?).map(on_graph)
}

/// Er definisjonen et søk over hele tallinja på en graf som ikke er et polynom? Da spørres den
/// symbolske motoren hver gang verdiene endres.
pub(crate) fn needs_engine(state: &State, def: &Definition) -> bool {
    let env = GeoEnv::new(state);
    let costly = |id: ObjectId| match graph(state, id) {
        Some(Graph::Body { body, var, .. }) => !search::is_polynomial(body, var, &env),
        _ => false,
    };
    match *def {
        Definition::Root { object, from, to, .. }
        | Definition::Extremum { object, from, to, .. } => {
            search::is_whole(from, to) && costly(object)
        }
        Definition::GraphIntersection { a, b, from, to, .. } => {
            search::is_whole(from, to) && (costly(a) || costly(b))
        }
        _ => false,
    }
}

/// Intervallet det er søkt i, når en definisjon uten valgt intervall bare kunne søkes numerisk.
pub(crate) fn limited_search(state: &State, def: &Definition) -> Option<(f64, f64)> {
    let limited = match *def {
        Definition::Root { object, from, to, .. } if search::is_whole(from, to) => {
            all_roots(state, object).is_none()
        }
        Definition::Extremum { object, from, to, .. } if search::is_whole(from, to) => {
            all_extrema(state, object).is_none()
        }
        Definition::GraphIntersection { a, b, from, to, .. } if search::is_whole(from, to) => {
            all_intersections(state, a, b).is_none()
        }
        _ => false,
    };
    limited.then_some(DEFAULT_RANGE)
}

fn find_intersections(state: &State, a: ObjectId, b: ObjectId, from: f64, to: f64) -> Vec<Point2> {
    // En sirkel avgrenser søket selv, så den går rett til numerikken.
    let bounded = state.objects.get(&b).is_some_and(|o| o.value.as_circle().is_some());
    if search::is_whole(from, to) && !bounded {
        return match all_intersections(state, a, b) {
            Some(points) => points,
            None => find_intersections(state, a, b, DEFAULT_RANGE.0, DEFAULT_RANGE.1),
        };
    }
    let (Some(g), Some(other)) = (graph(state, a), state.objects.get(&b)) else {
        return Vec::new();
    };
    let env = GeoEnv::new(state);
    let f = |x: f64| g.at(&env, x);
    let on_graph = |xs: Vec<f64>| {
        xs.into_iter().map(|x| Point2::new(x, f(x))).filter(|p| p.is_finite()).collect::<Vec<_>>()
    };
    if let Some(l) = other.value.as_linear() {
        return straight_intersections(&f, l, from, to);
    }
    if let Some((c, r)) = other.value.as_circle() {
        let difference = |x: f64| (x - c.x).powi(2) + (f(x) - c.y).powi(2) - r * r;
        return on_graph(zeros(&difference, from.max(c.x - r), to.min(c.x + r)));
    }
    if let GeoValue::Conic(c) = &other.value {
        let at = |x: f64| crate::conic::value_at(&c.q, Point2::new(x, f(x)));
        return on_graph(zeros(&at, from, to));
    }
    let Some(h) = graph(state, b) else { return Vec::new() };
    let second = GeoEnv::new(state);
    on_graph(zeros(&|x| f(x) - h.at(&second, x), from, to))
}

fn straight_intersections(f: &dyn Fn(f64) -> f64, l: Linear, from: f64, to: f64) -> Vec<Point2> {
    let Some(unit) = l.dir.unit() else { return Vec::new() };
    let on_line = |p: &Point2| p.is_finite() && l.contains_param(l.project_unbounded(*p));
    if unit.x.abs() <= geom::EPS {
        let x = l.origin.x;
        let p = Point2::new(x, f(x));
        return Some(p).filter(|p| x >= from && x <= to && on_line(p)).into_iter().collect();
    }
    let n = unit.perp();
    let signed = |x: f64| n.x * (x - l.origin.x) + n.y * (f(x) - l.origin.y);
    zeros(&signed, from, to).into_iter().map(|x| Point2::new(x, f(x))).filter(on_line).collect()
}

/// Sammenligningene i en ulikhet, skrevet som randlikningene.
fn borders(expr: &Expr, out: &mut Vec<Expr>) {
    if let Expr::Relation { lhs, rhs, .. } = expr {
        out.push(Expr::binary(BinaryOp::Sub, (**lhs).clone(), (**rhs).clone()));
    } else {
        for child in expr.children() {
            borders(child, out);
        }
    }
}

/// Polylinjene som tegner et samplet objekt i utsnittet.
pub(crate) fn curves(state: &State, id: ObjectId, view: &Viewport) -> Vec<Vec<(f64, f64)>> {
    let Some(object) = state.objects.get(&id).filter(|o| o.value.is_defined()) else {
        return Vec::new();
    };
    // Parametrisert, ikke sporet i et rutenett.
    if let GeoValue::Conic(c) = &object.value {
        return c.polylines(view);
    }
    let env = GeoEnv::new(state);
    if let Some((body, var)) = body(object) {
        let range = (view.ymin, view.ymax);
        let g = Graph::Body { body, var, domain: bounds_of(object) };
        // Grafen tegnes bare over definisjonsmengden.
        let Some((from, to)) = within_domain(&g, &env, view.xmin, view.xmax) else {
            return Vec::new();
        };
        let width = view.px_width * (to - from) / (view.xmax - view.xmin);
        return sample_function(body, var, &env, from, to, width.max(2.0), range);
    }
    let Some(expr) = object.effective_expr() else { return Vec::new() };
    let resolution = (view.px_width / IMPLICIT_CELL_PX).clamp(100.0, 400.0) as usize;
    match (object.kind, &object.value) {
        (ObjectKind::Equation, _) => implicit_curve(expr, &env, view, resolution),
        (ObjectKind::Inequality, _) => {
            let mut sides = Vec::new();
            borders(expr, &mut sides);
            sides.iter().flat_map(|s| implicit_curve(s, &env, view, resolution)).collect()
        }
        (ObjectKind::Curve, _) if crate::ode::is_call(expr) => {
            crate::ode::curves(state, expr, view)
        }
        (ObjectKind::Curve, GeoValue::Curve { from, to }) => expression::curve_parts(expr)
            .map_or_else(Vec::new, |c| {
                sample_parametric(c.x, c.y, c.param, &env, (*from, *to), view)
            }),
        _ => Vec::new(),
    }
}

/// Omtrentlig avstand fra `p` til et samplet objekt, når den er innenfor `tolerance`.
pub(crate) fn distance(state: &State, id: ObjectId, p: Point2, tolerance: f64) -> Option<f64> {
    let object = state.objects.get(&id).filter(|o| o.value.is_defined())?;
    let env = GeoEnv::new(state);
    let nearest = |points: &mut dyn Iterator<Item = Point2>| {
        let mut last: Option<Point2> = None;
        let mut best = f64::INFINITY;
        for q in points {
            if !q.is_finite() {
                last = None;
                continue;
            }
            let d = match last {
                Some(from) => geom::segment(from, q).distance(p),
                None => q.distance(p),
            };
            best = best.min(d);
            last = Some(q);
        }
        (best <= tolerance).then_some(best)
    };
    if let Some((body, var)) = body(object) {
        let g = Graph::Body { body, var, domain: bounds_of(object) };
        return nearest(&mut (0..=32).map(|i| {
            let x = p.x + tolerance * (f64::from(i) / 16.0 - 1.0);
            Point2::new(x, g.at(&env, x))
        }));
    }
    let expr = object.effective_expr()?;
    match (object.kind, &object.value) {
        (ObjectKind::Equation, _) => {
            let Expr::Equation { lhs, rhs } = expr else { return None };
            let difference = Expr::binary(BinaryOp::Sub, (**lhs).clone(), (**rhs).clone());
            let f = |x: f64, y: f64| {
                let with_x = BindVar { name: "x", value: x, parent: &env };
                let both = BindVar { name: "y", value: y, parent: &with_x };
                eval_f64(&difference, &both).unwrap_or(f64::NAN)
            };
            // Første ordens anslag: |F| / |∇F|.
            let h = tolerance * 1e-3;
            let gradient = ((f(p.x + h, p.y) - f(p.x - h, p.y)) / (2.0 * h))
                .hypot((f(p.x, p.y + h) - f(p.x, p.y - h)) / (2.0 * h));
            let d = f(p.x, p.y).abs() / gradient;
            (d <= tolerance).then_some(d)
        }
        (ObjectKind::Curve, _) if crate::ode::is_call(expr) => {
            crate::ode::distance(state, expr, p, tolerance)
        }
        (ObjectKind::Curve, GeoValue::Curve { from, to }) => {
            let c = expression::curve_parts(expr)?;
            nearest(&mut (0..=CURVE_PROBES).map(|i| {
                let t = from + (to - from) * f64::from(i) / f64::from(CURVE_PROBES);
                let at = BindVar { name: c.param, value: t, parent: &env };
                let value = |e: &Expr| eval_f64(e, &at).unwrap_or(f64::NAN);
                Point2::new(value(c.x), value(c.y))
            }))
        }
        _ => None,
    }
}

/// Definisjoner som gir et punkt på en graf, og nummeret de har.
pub(crate) fn graph_point(
    def: &Definition,
) -> Option<(std::mem::Discriminant<Definition>, ObjectId)> {
    match def {
        Definition::Root { object, .. }
        | Definition::Extremum { object, .. }
        | Definition::YIntercept { object } => Some((std::mem::discriminant(def), *object)),
        Definition::GraphIntersection { a, .. } => Some((std::mem::discriminant(def), *a)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::Construction;

    #[test]
    fn points_sharing_a_search_follow_the_graph() {
        let mut c = Construction::new();
        for text in ["a = 1", "f(x) = x^2 - a", "N = Nullpunkt(f)"] {
            let expr = c.parse(text).expect("tolkes");
            c.input(expr).expect("legges inn");
        }
        let a = c.find("a").expect("a");
        let roots = |c: &Construction| -> Vec<f64> {
            let mut x: Vec<f64> =
                c.objects().filter_map(|o| o.value.as_point().map(|p| p.x)).collect();
            x.sort_by(f64::total_cmp);
            x
        };
        assert_eq!(roots(&c).len(), 2);
        // Innenfor gliderens grenser.
        for value in [4.0, 5.0] {
            c.set_number(a, value).expect("glider");
            let found = roots(&c);
            assert!((found[0] + value.sqrt()).abs() < 1e-6, "{found:?}");
            assert!((found[1] - value.sqrt()).abs() < 1e-6, "{found:?}");
        }
    }
}
