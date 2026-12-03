//! Geometrisk sted: banen til et avhengig punkt `P` mens driveren `Q` går gjennom alt den kan – et
//! punkt på et objekt langs bæreren, eller en glider mellom grensene.
//!
//! Punktene regnes ut i en kladd med bare det `P` bygger på. For hver verdi av driveren regnes bare
//! kjeden fra driveren til `P` ut på nytt. Samplingen er adaptiv: den deler intervaller der kurven
//! bøyer, hopper eller slutter å finnes.
//!
//! Kurven avhenger ikke av hvor driveren står, så den huskes til noe annet den bygger på endres. Under
//! en bevegelse samples den grovt og merkes ventende; den fine kurven kommer når bevegelsen slippes
//! (se [`crate::defer`]).

use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::sync::Arc;
use std::time::{Duration, Instant};

use skolecas_expr::Expr;
use skolecas_sheet::Sheet;

use crate::construction::{GeoObject, State, literal};
use crate::defer::Deferral;
use crate::graph;
use crate::inline;
use crate::symbolic::{self, StateLookup};
use crate::{Definition, GeoError, GeoValue, ObjectId, ObjectKind, Point2, SliderSpec};

/// Punkter lenger unna enn dette regnes som utenfor.
const FAR: f64 = 1e9;

/// Hvor nøye kurven samples.
struct Quality {
    /// Intervaller i første runde.
    start: usize,
    /// Flest punkter i alt.
    max: usize,
    /// Flest delinger av et intervall.
    passes: u32,
    /// Avviket fra korden som godtas, som andel av kurvens utstrekning.
    flatness: f64,
    /// Lengste korde, som andel av utstrekningen.
    chord: f64,
    /// Tiden samplingen får bruke.
    time: Duration,
    /// Godtas en kurve som bare rakk å bli delvis forfinet innen tiden? Bare under en bevegelse:
    /// ellers skal kurven bare avhenge av innholdet, så antall utregninger er grensen, og tiden en
    /// nødbrems som forkaster hele kurven.
    partial: bool,
}

const FINE: Quality = Quality {
    start: 180,
    max: 3000,
    passes: 10,
    flatness: 0.001,
    chord: 0.02,
    time: Duration::from_secs(5),
    partial: false,
};

/// Som [`FINE`], for kjeder der hvert punkt krever den symbolske motoren.
const HEAVY: Quality = Quality { start: 72, max: 240, ..FINE };

const COARSE: Quality = Quality {
    start: 72,
    max: 160,
    passes: 3,
    flatness: 0.006,
    chord: 0.08,
    time: Duration::from_millis(6),
    partial: true,
};

/// Verdiene driveren går gjennom.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Domain {
    /// Fra `from` til `to`.
    Range { from: f64, to: f64 },
    /// Hele tallinja, tettest nær null; `reach` er omtrent så langt halve intervallet rekker.
    Unbounded { reach: f64 },
    /// Strålen: fra null og utover.
    Positive { reach: f64 },
}

impl Domain {
    /// Parameteren ved `u` i `[0, 1]`.
    fn at(self, u: f64) -> f64 {
        match self {
            Domain::Range { from, to } => from + u * (to - from),
            Domain::Unbounded { reach } => {
                let v = (2.0 * u - 1.0).clamp(-0.999, 0.999);
                reach * v / (1.0 - v * v)
            }
            Domain::Positive { reach } => {
                let v = u.clamp(0.0, 0.999);
                reach * v / (1.0 - v * v)
            }
        }
    }
}

/// Hvordan driveren settes til en verdi.
#[derive(Debug, Clone, PartialEq)]
enum Drive {
    OnObject { object: ObjectId },
    Around { from: ObjectId },
    Written(crate::InlineDef),
    Number { angle: bool },
}

/// Alt kurven bygger på. Like nøkler gir like kurver.
#[derive(Debug, Clone)]
pub(crate) struct Key {
    point: ObjectId,
    drive: Drive,
    domain: Domain,
    /// Definisjonene mellom driveren og punktet.
    chain: Vec<(ObjectId, Definition)>,
    /// Resten av det punktet og driveren bygger på; en uendret peker betyr et uendret objekt.
    outside: Vec<Arc<GeoObject>>,
    sheet: Option<Arc<Sheet>>,
    degrees: bool,
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.point == other.point
            && self.drive == other.drive
            && self.domain == other.domain
            && self.degrees == other.degrees
            && self.chain == other.chain
            && self.outside.len() == other.outside.len()
            && self.outside.iter().zip(&other.outside).all(|(a, b)| Arc::ptr_eq(a, b))
            && match (&self.sheet, &other.sheet) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (a, b) => a.is_none() && b.is_none(),
            }
    }
}

/// Så mange ganger prøves en fin kurve med samme innhold før nødbremsens svar blir stående.
const ATTEMPTS: u8 = 2;

/// Det som huskes om et geometrisk sted. Hører ikke til innholdet.
#[derive(Debug, Clone)]
pub(crate) struct Memo {
    key: Key,
    fine: bool,
    /// Fine kurver med denne nøkkelen som nødbremsen har stanset.
    failures: u8,
}

impl Memo {
    /// Er det ikke mer å regne ut for dette innholdet?
    fn settled(&self) -> bool {
        self.fine || self.failures >= ATTEMPTS
    }
}

/// Tiden samplingen får bruke.
fn time_limit(quality: &Quality) -> Duration {
    #[cfg(test)]
    if let Some(limit) = tests::TIME_LIMIT.get() {
        return limit;
    }
    quality.time
}

/// Objektene `id` bygger på, med seg selv sist; foreldre står foran barn.
fn ancestors(state: &State, id: ObjectId, seen: &mut BTreeSet<ObjectId>, out: &mut Vec<ObjectId>) {
    // Egen stakk, så lange kjeder ikke gir dyp rekursjon.
    let mut stack = vec![(id, false)];
    while let Some((id, expanded)) = stack.pop() {
        if expanded {
            out.push(id);
            continue;
        }
        if !seen.insert(id) {
            continue;
        }
        stack.push((id, true));
        if let Some(object) = state.objects.get(&id) {
            stack.extend(object.parents().iter().rev().map(|p| (*p, false)));
        }
    }
}

/// Kjeden fra driveren til punktet: det punktet bygger på som igjen bygger på driveren, i
/// regnerekkefølge. Tom når punktet ikke avhenger av driveren.
fn chain(state: &State, order: &[ObjectId], driver: ObjectId) -> Vec<ObjectId> {
    let mut moving = BTreeSet::from([driver]);
    let mut out = Vec::new();
    for id in order {
        let follows =
            state.objects.get(id).is_some_and(|o| o.parents().iter().any(|p| moving.contains(p)));
        if follows && *id != driver {
            moving.insert(*id);
            out.push(*id);
        }
    }
    out
}

fn is_driver_point(object: &GeoObject) -> bool {
    matches!(
        object.definition,
        Definition::PointOnObject { .. } | Definition::PointAtDistance { .. }
    ) || matches!(&object.definition, Definition::Inline(d) if d.is_point_on_object())
}

fn is_driver_number(object: &GeoObject) -> bool {
    matches!(object.kind, ObjectKind::Number | ObjectKind::Angle)
        && object.parents().is_empty()
        && object.slider.is_some()
        && matches!(object.definition, Definition::Expression(_))
}

/// Sjekk at `point` kan tegne et sted drevet av `driver`.
pub(crate) fn analyze(state: &State, point: ObjectId, driver: ObjectId) -> Result<(), GeoError> {
    let traced = state.get(point)?;
    if traced.kind != ObjectKind::Point {
        return Err(GeoError::WrongType { name: traced.name.clone(), found: traced.kind });
    }
    let moving = state.get(driver)?;
    if !is_driver_point(moving) && !is_driver_number(moving) {
        return Err(GeoError::InvalidDefinition(
            "det andre argumentet må være et punkt på et objekt eller en glider",
        ));
    }
    let mut order = Vec::new();
    ancestors(state, point, &mut BTreeSet::new(), &mut order);
    if point == driver || !order.contains(&driver) {
        return Err(GeoError::InvalidDefinition("punktet må være avhengig av det som flyttes"));
    }
    Ok(())
}

/// Parameterintervallet til et punkt på `carrier`.
fn carrier_domain(carrier: &GeoValue) -> Option<Domain> {
    let turn = Domain::Range { from: 0.0, to: TAU };
    // Rette bærere: parameteren måles i lengden av retningsvektoren.
    let reach = |length: f64| (4.0 / length.max(1e-6)).max(1.0);
    Some(match carrier {
        GeoValue::Circle { .. } => turn,
        GeoValue::Polygon(_) => Domain::Range { from: 0.0, to: 1.0 },
        GeoValue::Segment { .. } | GeoValue::Vector { .. } | GeoValue::Arc(_) => {
            Domain::Range { from: 0.0, to: 1.0 }
        }
        GeoValue::Line(l) => Domain::Unbounded { reach: reach(l.dir.norm()) },
        GeoValue::Ray { dir, .. } => Domain::Positive { reach: reach(dir.norm()) },
        GeoValue::Conic(c) => match c.shape {
            crate::ConicShape::Parabola { p, .. } => {
                Domain::Unbounded { reach: (8.0 * p.abs()).max(4.0) }
            }
            // Ellipser, hyperbler og linjepar har vinkelparametre; polene bryter kurven.
            _ => turn,
        },
        _ => return None,
    })
}

struct Plan {
    key: Key,
    driver: ObjectId,
    /// Alt kladden trenger.
    needed: Vec<ObjectId>,
}

impl Plan {
    fn new(state: &State, point: ObjectId, driver: ObjectId) -> Option<Plan> {
        let mut seen = BTreeSet::new();
        let mut order = Vec::new();
        ancestors(state, point, &mut seen, &mut order);
        let moving = chain(state, &order, driver);
        if !moving.contains(&point) {
            return None;
        }
        ancestors(state, driver, &mut seen, &mut order);
        let object = state.objects.get(&driver)?;
        let (drive, domain) = match &object.definition {
            Definition::PointOnObject { object: carrier, .. } => (
                Drive::OnObject { object: *carrier },
                carrier_domain(&state.objects.get(carrier)?.value)?,
            ),
            Definition::PointAtDistance { from, .. } => {
                (Drive::Around { from: *from }, Domain::Range { from: 0.0, to: TAU })
            }
            Definition::Inline(def) if def.is_point_on_object() => {
                let carrier = inline::carrier(state, def)?;
                (Drive::Written(def.without_parameter()), carrier_domain(&carrier)?)
            }
            Definition::Expression(_) if is_driver_number(object) => {
                let SliderSpec { min, max, .. } = object.slider?;
                let angle = object.kind == ObjectKind::Angle;
                (Drive::Number { angle }, Domain::Range { from: min, to: max })
            }
            _ => return None,
        };
        let mut key = Key {
            point,
            drive,
            domain,
            chain: Vec::with_capacity(moving.len()),
            outside: Vec::new(),
            sheet: None,
            degrees: state.degrees,
        };
        // Lengden i `PunktIAvstand` hører til driverens definisjon, uten vinkelen.
        if let Definition::PointAtDistance { from, length, .. } = &object.definition {
            let still =
                Definition::PointAtDistance { from: *from, length: length.clone(), angle: 0.0 };
            key.chain.push((driver, still));
        }
        for id in &order {
            let object = state.objects.get(id)?;
            if moving.contains(id) {
                key.chain.push((*id, object.definition.clone()));
            } else if *id != driver {
                key.outside.push(Arc::clone(object));
            }
            if key.sheet.is_none() && object.effective_expr().is_some_and(reads_cells) {
                key.sheet = Some(state.sheet.shared());
            }
        }
        Some(Plan { key, driver, needed: order })
    }

    /// Hvor nøye den ferdige kurven samples: avgjort av hva kjeden består av, ikke av klokka.
    fn fine(&self, state: &State) -> &'static Quality {
        let lookup = StateLookup(state);
        let heavy = self.key.chain.iter().any(|(_, def)| match def {
            Definition::Expression(e) => symbolic::contains(e, &lookup),
            // Søk i en skrevet graf bygger en kladd og kan spørre motoren for hvert punkt.
            Definition::Inline(d) => d.searches_interval(),
            other => graph::needs_engine(state, other),
        });
        if heavy { &HEAVY } else { &FINE }
    }

    /// Kladden med bare det punktet bygger på.
    fn scratch(&self, state: &State) -> State {
        State {
            objects: self
                .needed
                .iter()
                .filter_map(|id| state.objects.get(id).map(|o| (*id, Arc::clone(o))))
                .collect(),
            names: Arc::clone(&state.names),
            temporary_names: state.temporary_names.clone(),
            degrees: state.degrees,
            sheet: state.sheet.clone(),
            deferred: Deferral::default(),
            ..State::default()
        }
    }

    /// Sett driveren til parameteren `t` og regn ut kjeden. Gir punktet.
    fn point_at(&self, scratch: &mut State, t: f64) -> Option<Point2> {
        let definition = match &self.key.drive {
            Drive::OnObject { object } => Definition::PointOnObject { object: *object, param: t },
            Drive::Around { .. } => match &scratch.objects.get(&self.driver)?.definition {
                Definition::PointAtDistance { from, length, .. } => {
                    Definition::PointAtDistance { from: *from, length: length.clone(), angle: t }
                }
                _ => return None,
            },
            Drive::Written(def) => Definition::Inline(def.with_parameter(literal(t).ok()?)),
            Drive::Number { angle } => {
                let value = if *angle {
                    Expr::unary(skolecas_expr::UnaryOp::Degree, literal(t.to_degrees()).ok()?)
                } else {
                    literal(t).ok()?
                };
                Definition::Expression(value)
            }
        };
        scratch.get_mut(self.driver).ok()?.definition = definition;
        scratch.refresh(self.driver);
        for (id, _) in &self.key.chain {
            if *id != self.driver {
                scratch.refresh(*id);
            }
        }
        scratch
            .objects
            .get(&self.key.point)?
            .value
            .as_point()
            .filter(|p| p.x.abs() < FAR && p.y.abs() < FAR)
    }

    /// Kurven, eller `None` når den ikke ble ferdig innen tiden.
    fn sample(&self, state: &State, quality: &Quality) -> Option<Vec<Vec<Point2>>> {
        let started = Instant::now();
        // Grafsøk huskes per objekt gjennom en omregning, men i kladden endres grafene hele tiden.
        let _own = graph::Unshared::begin();
        let mut scratch = self.scratch(state);
        let mut at = |u: f64| self.point_at(&mut scratch, self.key.domain.at(u));
        let mut samples = Vec::with_capacity(quality.start + 1);
        for i in 0..=quality.start {
            if i % 8 == 0 && i > 0 && started.elapsed() > time_limit(quality) {
                return None;
            }
            let u = i as f64 / quality.start as f64;
            samples.push((u, at(u)));
        }
        let scale = Scale::of(&samples);
        let mut open = vec![true; quality.start];
        let mut count = samples.len();
        for _ in 0..quality.passes {
            if !open.contains(&true) || count >= quality.max {
                break;
            }
            let mut next = Vec::with_capacity(samples.len() * 2);
            let mut next_open = Vec::with_capacity(samples.len() * 2);
            next.push(samples[0]);
            for (pair, wanted) in samples.windows(2).zip(&open) {
                let ((u, a), (v, b)) = (pair[0], pair[1]);
                if *wanted && count < quality.max && started.elapsed() <= time_limit(quality) {
                    let middle = (u + v) / 2.0;
                    let m = at(middle);
                    count += 1;
                    let split = match (a, m, b) {
                        (Some(a), Some(m), Some(b)) => {
                            let size = scale.near(m);
                            let flat = off_chord(a, b, m) <= quality.flatness * size;
                            !flat || a.distance(b) > quality.chord * size
                        }
                        (None, None, None) => false,
                        _ => true,
                    };
                    next.push((middle, m));
                    next_open.extend([split, split]);
                } else {
                    next_open.push(false);
                }
                next.push((v, b));
            }
            samples = next;
            open = next_open;
        }
        if !quality.partial && started.elapsed() > time_limit(quality) {
            return None;
        }
        // Et langt sprang mellom naboer som er delt helt ned, er et brudd i kurven.
        let finest = 1.5 / (quality.start as f64 * f64::from(1u32 << quality.passes));
        let mut lines = Vec::new();
        let mut line: Vec<Point2> = Vec::new();
        let mut last = 0.0;
        for (u, p) in samples {
            let broken = match (p, line.last()) {
                (Some(p), Some(q)) => u - last <= finest && p.distance(*q) > 0.5 * scale.near(p),
                (None, _) => true,
                _ => false,
            };
            if broken && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            if let Some(p) = p {
                line.push(p);
            }
            last = u;
        }
        lines.push(line);
        // Enslige punkter mellom brudd tegner ingenting.
        if lines.iter().any(|l| l.len() > 1) {
            lines.retain(|l| l.len() > 1);
        } else {
            lines.retain(|l| !l.is_empty());
        }
        Some(lines)
    }
}

fn reads_cells(expr: &Expr) -> bool {
    match expr {
        Expr::Symbol(s) => crate::sheet::cell_name(s).is_some(),
        other => other.children().into_iter().any(reads_cells),
    }
}

/// Målestokken kurven vurderes i: midten og utstrekningen til den midterste halvparten av punktene,
/// så grener mot uendelig ikke gjør den nære delen grov.
#[derive(Debug, Clone, Copy)]
struct Scale {
    middle: Point2,
    size: f64,
}

impl Scale {
    fn of(samples: &[(f64, Option<Point2>)]) -> Scale {
        let spread = |pick: fn(Point2) -> f64| {
            let mut v: Vec<f64> = samples.iter().filter_map(|(_, p)| p.map(pick)).collect();
            if v.is_empty() {
                return (0.0, 0.0);
            }
            v.sort_by(f64::total_cmp);
            let (last, quarter) = (v.len() - 1, v.len() / 4);
            let inner = v[last - quarter] - v[quarter];
            // Står det meste stille, teller hele utstrekningen.
            let span = if inner > 0.0 { 2.0 * inner } else { v[last] - v[0] };
            (v[v.len() / 2], span)
        };
        let ((x, width), (y, height)) = (spread(|p| p.x), spread(|p| p.y));
        Scale { middle: Point2::new(x, y), size: width.hypot(height).max(1e-6) }
    }

    /// Målestokken ved `p`; den vokser utover, der det ikke trengs like fine detaljer.
    fn near(&self, p: Point2) -> f64 {
        self.size.max(p.distance(self.middle) / 2.0)
    }
}

/// Avstanden fra `m` til linjestykket `ab`.
fn off_chord(a: Point2, b: Point2, m: Point2) -> f64 {
    crate::geom::segment(a, b).distance(m)
}

/// Verdien utenfor den vanlige omregningen, f.eks. i en kladd for skrevne argumenter.
pub(crate) fn evaluate(state: &State, point: ObjectId, driver: ObjectId) -> GeoValue {
    value(Plan::new(state, point, driver).and_then(|p| {
        let quality = if state.deferred.active.is_some() { &COARSE } else { p.fine(state) };
        p.sample(state, quality)
    }))
}

fn value(lines: Option<Vec<Vec<Point2>>>) -> GeoValue {
    match lines {
        Some(lines) if !lines.is_empty() => GeoValue::Locus(lines),
        _ => GeoValue::Undefined,
    }
}

fn store(state: &mut State, id: ObjectId, value: GeoValue) {
    if state.objects.get(&id).is_some_and(|o| o.value != value)
        && let Ok(object) = state.get_mut(id)
    {
        object.value = value;
    }
}

/// Regn ut stedet `id` på nytt når noe det bygger på kan være endret.
pub(crate) fn refresh(state: &mut State, id: ObjectId, point: ObjectId, driver: ObjectId) {
    let Some(plan) = Plan::new(state, point, driver) else {
        state.loci.remove(&id);
        state.deferred.pending.remove(&id);
        store(state, id, GeoValue::Undefined);
        return;
    };
    let policy = state.deferred.active;
    if let Some(memo) = state.loci.get(&id)
        && memo.key == plan.key
        && (memo.settled() || policy.is_some())
    {
        if memo.settled() {
            state.deferred.pending.remove(&id);
        } else {
            state.deferred.pending.insert(id);
        }
        return;
    }
    let drawn = state.objects.get(&id).is_some_and(|o| o.value.is_defined());
    let lines = match policy {
        None => plan.sample(state, plan.fine(state)),
        // Er bildebudsjettet brukt opp, står forrige kurve til neste steg.
        Some(policy) if drawn && state.deferred.spent > policy.budget => {
            state.deferred.pending.insert(id);
            return;
        }
        Some(_) => {
            let started = Instant::now();
            let lines = plan.sample(state, &COARSE);
            state.deferred.spent += started.elapsed();
            if lines.is_none() {
                state.deferred.pending.insert(id);
                return;
            }
            lines
        }
    };
    if policy.is_some() {
        state.deferred.pending.insert(id);
    } else {
        state.deferred.pending.remove(&id);
    }
    // En kurve nødbremsen stanset, er ikke ferdig og prøves igjen, men ikke i det uendelige.
    let fine = policy.is_none() && lines.is_some();
    let failures = if policy.is_none() && lines.is_none() {
        let before = state.loci.get(&id).filter(|m| m.key == plan.key).map_or(0, |m| m.failures);
        before.saturating_add(1)
    } else {
        0
    };
    state.loci.insert(id, Arc::new(Memo { key: plan.key, fine, failures }));
    store(state, id, value(lines));
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::Construction;

    thread_local! {
        /// Erstatter tidsgrensen, så nødbremsen kan prøves uten en treg kjede.
        pub(super) static TIME_LIMIT: Cell<Option<Duration>> = const { Cell::new(None) };
    }

    fn limited<T>(limit: Option<Duration>, job: impl FnOnce() -> T) -> T {
        TIME_LIMIT.set(limit);
        let result = job();
        TIME_LIMIT.set(None);
        result
    }

    fn add(c: &mut Construction, text: &str) -> ObjectId {
        let expr = c.parse(text).expect("tolkes");
        c.input(expr).expect("legges inn")[0]
    }

    /// Et sted nødbremsen stanset da det ble laget, og driveren.
    fn stopped(c: &mut Construction) -> (ObjectId, ObjectId) {
        let t = add(c, "t = 1");
        add(c, "P = (t, t^2)");
        let s = limited(Some(Duration::ZERO), || add(c, "s = GeometriskSted(P, t)"));
        assert_eq!(c.value(s), Some(&GeoValue::Undefined));
        (t, s)
    }

    #[test]
    fn a_stopped_curve_is_tried_again() {
        let mut c = Construction::new();
        let (t, s) = stopped(&mut c);
        c.set_number(t, 2.0).expect("tall");
        assert!(matches!(c.value(s), Some(GeoValue::Locus(_))), "{:?}", c.value(s));
    }

    #[test]
    fn a_curve_that_is_stopped_twice_is_left_alone_until_its_content_changes() {
        let mut c = Construction::new();
        let (t, s) = stopped(&mut c);
        limited(Some(Duration::ZERO), || c.set_number(t, 2.0).expect("tall"));
        // Driveren er ikke en del av innholdet, så hver innstilling skal ikke koste en ny runde.
        c.set_number(t, 3.0).expect("tall");
        assert_eq!(c.value(s), Some(&GeoValue::Undefined));
        c.set_degrees(true);
        assert!(matches!(c.value(s), Some(GeoValue::Locus(_))), "{:?}", c.value(s));
    }
}
