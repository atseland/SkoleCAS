//! Tilstandsmaskinen bak klikkbaserte verktøy.
//!
//! Klikk samles opp som «valg» i økten. Nye punkter opprettes først når verktøyet har alt det
//! trenger, så et avbrutt verktøy etterlater ingenting, og hele resultatet blir ett angresteg.

use serde::{Deserialize, Serialize};
use skolecas_expr::Expr;
use skolecas_expr::commands::{self, Op, TextOp};

use crate::compute::{intersect, intersection_count, project};
// --- dynamics ---
use crate::ShapeDef;
use crate::construction::literal;
use crate::graph;
use crate::primitives::{self, primitive};
use crate::{
    Construction, Definition, GeoError, GeoPrimitive, ObjectId, ObjectKind, Point2, Shape,
    SliderSpec, Style,
};

/// Flest skjæringspunkter mellom to grafer ett verktøyvalg lager.
const MAX_CROSSINGS: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tool {
    /// Flytting håndteres av kalleren med [`Construction::drag_point`] og `drag_object`.
    Move,
    Point,
    PointOnObject,
    Intersect,
    Midpoint,
    Line,
    Segment,
    /// Startpunkt og en lengde.
    SegmentFixedLength,
    Ray,
    Vector,
    Parallel,
    Perpendicular,
    PerpBisector,
    /// Tre punkter (det midterste er toppunktet), eller to rette linjer.
    AngleBisector,
    Tangents,
    /// Klikk hjørnene og avslutt på det første.
    Polygon,
    /// To punkter og antall hjørner.
    RegularPolygon,
    CircleCenterPoint,
    CircleCenterRadius,
    Circle3Points,
    /// Tre punkter; det midterste er toppunktet.
    Angle,
    Distance,
    Area,
    Slope,
    /// Objekt, deretter speilingslinje eller -punkt.
    Reflect,
    /// Objekt, sentrum og vinkel.
    Rotate,
    /// Objekt, deretter vektor.
    Translate,
    /// Objekt, sentrum og faktor.
    Dilate,
    Slider,
    // --- conic ---
    /// To brennpunkter og et punkt på kurven.
    Ellipse,
    Hyperbola,
    /// Brennpunkt og styrelinje, i valgfri rekkefølge.
    Parabola,
    ConicFivePoints,
    // --- locus ---
    /// Punktet som skal tegne stedet, deretter punktet på et objekt som flyttes.
    Locus,
    // --- dynamics ---
    /// Hjørnet medianen går fra, deretter de to andre.
    Median,
    /// En mangekant, eller tre hjørner.
    Centroid,
    Circumcenter,
    Incenter,
    Incircle,
    /// Sentrum, startpunkt og et punkt i retningen buen ender.
    Arc,
    ArcThrough,
    Sector,
    SectorThrough,
    Semicircle,
    /// Et linjestykke eller to punkter som gir radien, deretter sentrum.
    Compass,
    /// Et punkt eller et sted i planet, deretter teksten.
    Text,
}

/// Et klikk der kalleren selv har bestemt hva som ble truffet.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Click {
    pub target: Option<ObjectId>,
    pub position: Point2,
}

impl Click {
    pub fn at(x: f64, y: f64) -> Click {
        Click { target: None, position: Point2::new(x, y) }
    }

    pub fn on(target: ObjectId, x: f64, y: f64) -> Click {
        Click { target: Some(target), position: Point2::new(x, y) }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ToolOutcome {
    /// Klikket kunne ikke brukes.
    Ignored,
    /// Klikket er registrert; verktøyet venter på flere.
    Pending,
    /// Alle klikk er gjort; kall [`ToolSession::provide_value`] (lengde, radius, vinkel eller
    /// antall hjørner).
    NeedsValue,
    /// Nye objekter, inkludert punkter som ble laget av klikkene.
    Created(Vec<ObjectId>),
}

/// Hva neste klikk kan være.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Slot {
    /// Et punkt; opprettes om nødvendig.
    Point,
    /// Et eksisterende objekt av riktig type.
    Object(fn(ObjectKind) -> bool),
    /// Et eksisterende objekt av riktig type, ellers et punkt.
    ObjectOrPoint(fn(ObjectKind) -> bool),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Choice {
    Existing(ObjectId),
    /// Et punkt som opprettes når verktøyet fullføres.
    New(Definition),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pick {
    pub(crate) choice: Choice,
    pub(crate) kind: ObjectKind,
    pub(crate) position: Point2,
}

fn is_circle(k: ObjectKind) -> bool {
    // --- conic --- tangentverktøyet virker på begge.
    matches!(k, ObjectKind::Circle | ObjectKind::Conic)
}

fn is_vector(k: ObjectKind) -> bool {
    k == ObjectKind::Vector
}

fn has_midpoint(k: ObjectKind) -> bool {
    matches!(k, ObjectKind::Segment | ObjectKind::Circle | ObjectKind::Conic)
}

fn has_endpoints(k: ObjectKind) -> bool {
    matches!(k, ObjectKind::Segment | ObjectKind::Vector)
}

fn has_area(k: ObjectKind) -> bool {
    matches!(k, ObjectKind::Polygon | ObjectKind::Circle | ObjectKind::Conic | ObjectKind::Sector)
}

fn can_intersect(k: ObjectKind) -> bool {
    k.is_intersectable() || k.may_be_graph()
}

impl Tool {
    fn needs_value(self) -> bool {
        matches!(
            self,
            Tool::SegmentFixedLength
                | Tool::RegularPolygon
                | Tool::CircleCenterRadius
                | Tool::Rotate
                | Tool::Dilate
                | Tool::Text
        )
    }

    /// Hva neste klikk kan være, gitt valgene så langt. `None` når verktøyet ikke tar flere.
    fn slot(self, picks: &[Pick]) -> Option<Slot> {
        use ObjectKind as K;
        use Slot::{Object, ObjectOrPoint, Point};
        use Tool as T;

        let first = picks.first().map(|p| p.kind);
        let count = picks.len();
        match (self, count) {
            (T::Move | T::Slider, _) => None,
            (T::Point, 0) => Some(Point),
            (T::PointOnObject, 0) => Some(Object(K::is_path)),
            (T::Intersect, 0 | 1) => Some(Object(can_intersect)),
            (T::Midpoint, 0) => Some(ObjectOrPoint(has_midpoint)),
            (T::Midpoint, 1) if first == Some(K::Point) => Some(Point),
            (T::Line | T::Segment | T::Ray | T::Vector, 0 | 1) => Some(Point),
            (T::CircleCenterPoint | T::RegularPolygon, 0 | 1) => Some(Point),
            (T::SegmentFixedLength | T::CircleCenterRadius, 0) => Some(Point),
            (T::Parallel | T::Perpendicular, 0) => Some(ObjectOrPoint(K::has_direction)),
            (T::Parallel | T::Perpendicular, 1) if first == Some(K::Point) => {
                Some(Object(K::has_direction))
            }
            (T::Parallel | T::Perpendicular, 1) => Some(Point),
            (T::PerpBisector, 0) => Some(ObjectOrPoint(has_endpoints)),
            (T::PerpBisector, 1) if first == Some(K::Point) => Some(Point),
            (T::AngleBisector, 0) => Some(ObjectOrPoint(K::is_straight)),
            (T::AngleBisector, 1) if first == Some(K::Point) => Some(Point),
            (T::AngleBisector, 1) => Some(Object(K::is_straight)),
            (T::AngleBisector, 2) if first == Some(K::Point) => Some(Point),
            (T::Angle | T::Circle3Points, 0..=2) => Some(Point),
            (T::Tangents, 0) => Some(ObjectOrPoint(is_circle)),
            (T::Tangents, 1) if first == Some(K::Point) => Some(Object(is_circle)),
            (T::Tangents, 1) => Some(Point),
            (T::Polygon, _) => Some(Point),
            (T::Distance, 0) => Some(ObjectOrPoint(K::is_straight)),
            (T::Distance, 1) if first == Some(K::Point) => Some(ObjectOrPoint(K::is_straight)),
            (T::Distance, 1) => Some(Point),
            (T::Area, 0) => Some(Object(has_area)),
            (T::Slope, 0) => Some(Object(K::has_direction)),
            (T::Reflect | T::Rotate | T::Translate | T::Dilate, 0) => {
                Some(Object(K::is_transformable))
            }
            (T::Reflect, 1) => Some(ObjectOrPoint(K::is_straight)),
            (T::Rotate | T::Dilate, 1) => Some(Point),
            (T::Translate, 1) => Some(Object(is_vector)),
            // --- conic ---
            (T::Ellipse | T::Hyperbola, 0..=2) => Some(Point),
            (T::ConicFivePoints, 0..=4) => Some(Point),
            // --- locus ---
            (T::Locus, 0 | 1) => Some(Object(|k| k == K::Point)),
            // --- dynamics ---
            (
                T::Median
                | T::Circumcenter
                | T::Incenter
                | T::Incircle
                | T::Arc
                | T::ArcThrough
                | T::Sector
                | T::SectorThrough,
                0..=2,
            ) => Some(Point),
            (T::Semicircle, 0 | 1) => Some(Point),
            (T::Centroid, 0) => Some(ObjectOrPoint(|k| k == K::Polygon)),
            (T::Centroid, 1 | 2) if first == Some(K::Point) => Some(Point),
            (T::Compass, 0) => Some(ObjectOrPoint(|k| k == K::Segment)),
            (T::Compass, 1) => Some(Point),
            (T::Compass, 2) if first == Some(K::Point) => Some(Point),
            (T::Text, 0) => Some(Point),
            (T::Parabola, 0) => Some(ObjectOrPoint(K::is_straight)),
            (T::Parabola, 1) if first == Some(K::Point) => Some(Object(K::is_straight)),
            (T::Parabola, 1) => Some(Point),
            _ => None,
        }
    }
}

/// Et nytt punkt på stedet: på kurven `on` hvis oppgitt, ellers fritt.
fn new_point(c: &Construction, on: Option<ObjectId>, at: Point2) -> Pick {
    let definition = on
        .and_then(|id| {
            let param = project(c.value(id)?, at)?;
            Some(Definition::PointOnObject { object: id, param })
        })
        .unwrap_or(Definition::FreePoint { x: at.x, y: at.y });
    Pick { choice: Choice::New(definition), kind: ObjectKind::Point, position: at }
}

fn existing(c: &Construction, id: ObjectId, at: Point2) -> Option<Pick> {
    let object = c.get(id)?;
    let position = object.value.as_point().unwrap_or(at);
    Some(Pick { choice: Choice::Existing(id), kind: object.kind, position })
}

/// Tolk et klikk med oppgitt mål.
pub(crate) fn resolve_click(c: &Construction, slot: Slot, click: Click) -> Option<Pick> {
    let target = click.target.and_then(|id| c.get(id));
    let wanted = |k: ObjectKind| match slot {
        Slot::Point => k == ObjectKind::Point,
        Slot::Object(f) => f(k),
        Slot::ObjectOrPoint(f) => k == ObjectKind::Point || f(k),
    };
    match (target, slot) {
        (Some(o), _) if wanted(o.kind) => existing(c, o.id, click.position),
        (_, Slot::Object(_)) => None,
        (o, _) => {
            let carrier = o.filter(|o| o.kind.is_path()).map(|o| o.id);
            Some(new_point(c, carrier, click.position))
        }
    }
}

/// Definisjonene av skjæringspunktene mellom to objekter, med punktet hver gir. Grafer søkes i
/// `view`.
fn intersections_between(
    c: &Construction,
    a: ObjectId,
    b: ObjectId,
    view: (f64, f64),
) -> Vec<(Definition, Point2)> {
    let (Some(first), Some(second)) = (c.get(a), c.get(b)) else { return Vec::new() };
    if first.kind.is_intersectable() && second.kind.is_intersectable() {
        return (0..intersection_count(first.kind, second.kind))
            .filter_map(|index| {
                let p = intersect(&first.value, &second.value, index)?;
                Some((Definition::Intersection { a, b, index }, p))
            })
            .collect();
    }
    // Grafen må stå først.
    let (a, b) = if first.kind.may_be_graph() { (a, b) } else { (b, a) };
    if !c.get(a).is_some_and(graph::is_graph) {
        return Vec::new();
    }
    let (from, to) = view;
    graph::intersections(&c.state, a, b, from, to)
        .into_iter()
        .take(MAX_CROSSINGS)
        .enumerate()
        .map(|(index, p)| (Definition::GraphIntersection { a, b, index, from, to }, p))
        .collect()
}

/// To kurver blant treffene som skjærer hverandre ved `at`, som definisjon av skjæringspunktet.
fn intersection_near(
    c: &Construction,
    hits: &[ObjectId],
    at: Point2,
    tolerance: f64,
    view: (f64, f64),
) -> Option<(Definition, Point2)> {
    let curves: Vec<_> = hits
        .iter()
        .filter_map(|id| c.get(*id))
        .filter(|o| can_intersect(o.kind))
        .map(|o| o.id)
        .collect();
    let mut best: Option<(f64, Definition, Point2)> = None;
    for (i, a) in curves.iter().enumerate() {
        for b in &curves[i + 1..] {
            for (definition, p) in intersections_between(c, *a, *b, view) {
                let d = p.distance(at);
                if d <= tolerance && best.as_ref().is_none_or(|(bd, ..)| d < *bd) {
                    best = Some((d, definition, p));
                }
            }
        }
    }
    best.map(|(_, def, p)| (def, p))
}

/// Tolk et klikk i verdenskoordinater ved hjelp av treffsøk.
pub(crate) fn resolve_world(
    c: &Construction,
    slot: Slot,
    at: Point2,
    tolerance: f64,
    view: (f64, f64),
) -> Option<Pick> {
    let hits = c.hit_test(at.x, at.y, tolerance);
    let first_matching = |f: fn(ObjectKind) -> bool| {
        hits.iter().copied().find(|id| c.get(*id).is_some_and(|o| f(o.kind)))
    };
    if let Slot::Object(f) = slot {
        return existing(c, first_matching(f)?, at);
    }
    if let Some(p) = first_matching(|k| k == ObjectKind::Point) {
        return existing(c, p, at);
    }
    if let Slot::ObjectOrPoint(f) = slot
        && let Some(id) = first_matching(f)
    {
        return existing(c, id, at);
    }
    // Bare treff på selve streken binder et nytt punkt; inne i en mangekant blir det fritt.
    let on_stroke: Vec<ObjectId> = hits
        .iter()
        .copied()
        .filter(|id| c.distance_to(*id, at, tolerance).is_some_and(|d| d <= tolerance))
        .collect();
    if let Some((definition, position)) = intersection_near(c, &on_stroke, at, tolerance, view) {
        return Some(Pick { choice: Choice::New(definition), kind: ObjectKind::Point, position });
    }
    let carrier = on_stroke.into_iter().find(|id| c.get(*id).is_some_and(|o| o.kind.is_path()));
    let mut pick = new_point(c, carrier, at);
    if let Choice::New(Definition::PointOnObject { object, param }) = &pick.choice
        && let Some(p) = c.value(*object).and_then(|v| crate::compute::point_at(v, *param))
    {
        pick.position = p;
    }
    Some(pick)
}

/// En pågående verktøybruk.
#[derive(Debug, Clone)]
pub struct ToolSession {
    tool: Tool,
    picks: Vec<Pick>,
    value: Option<Expr>,
    slider: SliderSpec,
    /// Toleransen for å treffe igjen et punkt som ikke er opprettet ennå.
    tolerance: f64,
    /// `x`-intervallet grafer søkes i.
    view: (f64, f64),
}

impl ToolSession {
    pub fn new(tool: Tool) -> Self {
        ToolSession {
            tool,
            picks: Vec::new(),
            value: None,
            slider: SliderSpec::default(),
            tolerance: 1e-9,
            view: (-50.0, 50.0),
        }
    }

    /// `x`-intervallet skjæringer med grafer søkes i, normalt det synlige utsnittet.
    pub fn set_view(&mut self, from: f64, to: f64) {
        if from.is_finite() && to.is_finite() && from < to {
            self.view = (from, to);
        }
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// Antall registrerte valg.
    pub fn pick_count(&self) -> usize {
        self.picks.len()
    }

    /// Eksisterende objekter som er valgt så langt (til utheving).
    pub fn selected(&self) -> Vec<ObjectId> {
        self.picks
            .iter()
            .filter_map(|p| match p.choice {
                Choice::Existing(id) => Some(id),
                Choice::New(_) => None,
            })
            .collect()
    }

    /// Avbryt og start verktøyet på nytt.
    pub fn reset(&mut self) {
        self.picks.clear();
        self.value = None;
    }

    /// Oppgi verdien på forhånd (lengde, radius, vinkel, antall hjørner eller gliderverdi).
    pub fn set_value(&mut self, value: Expr) {
        self.value = Some(value);
    }

    /// Grensene nye glidere får.
    pub fn set_slider(&mut self, spec: SliderSpec) {
        self.slider = spec;
    }

    /// Toleransen [`Self::click`] bruker for å lukke en mangekant mot et nytt førstepunkt.
    /// [`Self::click_world`] oppgir sin egen.
    pub fn set_tolerance(&mut self, tolerance: f64) {
        self.tolerance = tolerance;
    }

    /// Venter verktøyet på [`Self::provide_value`]?
    pub fn awaiting_value(&self) -> bool {
        self.tool.needs_value() && !self.picks.is_empty() && self.tool.slot(&self.picks).is_none()
    }

    /// Håndter et klikk der kalleren har bestemt målet.
    pub fn click(&mut self, c: &mut Construction, click: Click) -> Result<ToolOutcome, GeoError> {
        self.forget_deleted(c);
        if self.tool == Tool::Slider {
            return self.finish(c, click.position);
        }
        let Some(slot) = self.tool.slot(&self.picks) else { return Ok(ToolOutcome::Ignored) };
        match resolve_click(c, slot, click) {
            Some(pick) => self.accept(c, pick, click.position, self.tolerance),
            None => Ok(ToolOutcome::Ignored),
        }
    }

    /// Håndter et klikk i verdenskoordinater; `tolerance` er treffradien.
    pub fn click_world(
        &mut self,
        c: &mut Construction,
        position: Point2,
        tolerance: f64,
    ) -> Result<ToolOutcome, GeoError> {
        self.forget_deleted(c);
        if self.tool == Tool::Slider {
            return self.finish(c, position);
        }
        // Ett klikk i et kryss er nok for skjæringsverktøyet.
        if self.tool == Tool::Intersect && self.picks.is_empty() {
            let hits = c.hit_test(position.x, position.y, tolerance);
            if let Some((def, _)) = intersection_near(c, &hits, position, tolerance, self.view) {
                return c.add(def).map(|id| ToolOutcome::Created(vec![id]));
            }
        }
        let Some(slot) = self.tool.slot(&self.picks) else { return Ok(ToolOutcome::Ignored) };
        match resolve_world(c, slot, position, tolerance, self.view) {
            Some(pick) => self.accept(c, pick, position, tolerance),
            None => Ok(ToolOutcome::Ignored),
        }
    }

    /// Fullfør et verktøy som har svart [`ToolOutcome::NeedsValue`]. Ved feil beholdes klikkene.
    pub fn provide_value(
        &mut self,
        c: &mut Construction,
        value: Expr,
    ) -> Result<ToolOutcome, GeoError> {
        self.forget_deleted(c);
        if !self.awaiting_value() {
            return Err(GeoError::NoPendingValue);
        }
        self.value = Some(value);
        let at = self.picks.last().map_or(Point2::new(0.0, 0.0), |p| p.position);
        self.finish(c, at)
    }

    /// Valg kan peke på objekter som er slettet eller angret siden forrige klikk.
    fn forget_deleted(&mut self, c: &Construction) {
        let alive = |p: &Pick| match &p.choice {
            Choice::Existing(id) => c.get(*id).is_some(),
            Choice::New(def) => def.object_parents().iter().all(|id| c.get(*id).is_some()),
        };
        if !self.picks.iter().all(alive) {
            self.picks.clear();
        }
    }

    fn closes_polygon(&self, pick: &Pick, at: Point2, tolerance: f64) -> bool {
        self.tool == Tool::Polygon
            && self.picks.len() >= 3
            && self.picks.first().is_some_and(|first| match first.choice {
                Choice::Existing(_) => first.choice == pick.choice,
                Choice::New(_) => first.position.distance(at) <= tolerance,
            })
    }

    fn repeats(&self, pick: &Pick, tolerance: f64) -> bool {
        self.picks.iter().any(|p| match (&p.choice, &pick.choice) {
            (Choice::Existing(a), Choice::Existing(b)) => a == b,
            (Choice::New(_), Choice::New(_)) => p.position.distance(pick.position) <= tolerance,
            _ => false,
        })
    }

    fn accept(
        &mut self,
        c: &mut Construction,
        pick: Pick,
        at: Point2,
        tolerance: f64,
    ) -> Result<ToolOutcome, GeoError> {
        if self.closes_polygon(&pick, at, tolerance) {
            return self.finish(c, at);
        }
        let point_exists = self.tool == Tool::Point && matches!(pick.choice, Choice::Existing(_));
        if point_exists || self.repeats(&pick, tolerance) {
            return Ok(ToolOutcome::Ignored);
        }
        self.picks.push(pick);
        if self.tool.slot(&self.picks).is_some() {
            return Ok(ToolOutcome::Pending);
        }
        if self.tool.needs_value() && self.value.is_none() {
            return Ok(ToolOutcome::NeedsValue);
        }
        self.finish(c, at)
    }

    /// Opprett resultatet som ett angresteg.
    fn finish(&mut self, c: &mut Construction, at: Point2) -> Result<ToolOutcome, GeoError> {
        c.begin_group();
        match self.build(c, at) {
            Ok(created) => {
                c.end_group();
                self.reset();
                Ok(ToolOutcome::Created(created))
            }
            Err(e) => {
                c.cancel_group();
                if self.tool.needs_value() {
                    self.value = None;
                } else {
                    self.reset();
                }
                Err(e)
            }
        }
    }

    fn build(&self, c: &mut Construction, at: Point2) -> Result<Vec<ObjectId>, GeoError> {
        use Definition as D;
        use Tool as T;

        // --- dynamics --- en tekst på et nytt sted lager ikke noe punkt.
        if self.tool == T::Text {
            return self.build_text(c);
        }

        let mut created = Vec::new();
        let mut ids = Vec::new();
        let mut kinds = Vec::new();
        for pick in &self.picks {
            ids.push(match &pick.choice {
                Choice::Existing(id) => *id,
                Choice::New(def) => {
                    let id = c.add(def.clone())?;
                    created.push(id);
                    id
                }
            });
            kinds.push(pick.kind);
        }
        let value =
            || self.value.clone().ok_or(GeoError::InvalidDefinition("verktøyet mangler en verdi"));
        // Verktøy der rekkefølgen på punkt og annet objekt er valgfri.
        let point_last = |ids: &[ObjectId]| {
            if kinds.first() == Some(&ObjectKind::Point) {
                (ids[1], ids[0])
            } else {
                (ids[0], ids[1])
            }
        };

        let definitions: Vec<Definition> = match (self.tool, ids.as_slice()) {
            (T::Point | T::Move, _) => Vec::new(),
            (T::Slider, _) => {
                let initial = match &self.value {
                    Some(e) => c.eval(e)?,
                    None => 1.0,
                };
                let spec = SliderSpec { position: Some(at), ..self.slider };
                created.push(c.add_slider(None, initial, spec)?);
                Vec::new()
            }
            (T::PointOnObject, [carrier]) => {
                let param = c.value(*carrier).and_then(|v| project(v, at)).unwrap_or(0.0);
                vec![D::PointOnObject { object: *carrier, param }]
            }
            // --- conic --- med kjeglesnitt lages bare punktene som finnes (grenen under).
            (T::Intersect, [a, b])
                if kinds.iter().all(|k| k.is_intersectable())
                    && !kinds.contains(&ObjectKind::Conic) =>
            {
                (0..intersection_count(kinds[0], kinds[1]))
                    .map(|index| D::Intersection { a: *a, b: *b, index })
                    .collect()
            }
            (T::Intersect, [a, b]) => {
                let found: Vec<Definition> = intersections_between(c, *a, *b, self.view)
                    .into_iter()
                    .map(|(definition, _)| definition)
                    .collect();
                if found.is_empty() {
                    return Err(GeoError::InvalidDefinition("fant ingen skjæringspunkter"));
                }
                found
            }
            (T::Midpoint, [object]) => vec![D::Center { object: *object }],
            (T::Midpoint, [a, b]) => vec![D::Midpoint { a: *a, b: *b }],
            (T::Line, [a, b]) => vec![D::LineThrough { a: *a, b: *b }],
            (T::Segment, [a, b]) => vec![D::Segment { a: *a, b: *b }],
            (T::SegmentFixedLength, [from]) => {
                let end =
                    c.add(D::PointAtDistance { from: *from, length: value()?, angle: 0.0 })?;
                created.push(end);
                vec![D::Segment { a: *from, b: end }]
            }
            (T::Ray, [a, b]) => vec![D::Ray { start: *a, through: *b }],
            (T::Vector, [a, b]) => vec![D::Vector { from: *a, to: *b }],
            (T::Parallel, [_, _]) => {
                let (line, point) = point_last(&ids);
                vec![D::Parallel { line, point }]
            }
            (T::Perpendicular, [_, _]) => {
                let (line, point) = point_last(&ids);
                vec![D::Perpendicular { line, point }]
            }
            (T::PerpBisector, [segment]) => vec![D::SegmentBisector { segment: *segment }],
            (T::PerpBisector, [a, b]) => vec![D::PerpendicularBisector { a: *a, b: *b }],
            (T::AngleBisector, [a, v, b]) => vec![D::AngleBisector { a: *a, vertex: *v, c: *b }],
            (T::AngleBisector, [a, b]) => {
                (0..2).map(|index| D::LineBisector { a: *a, b: *b, index }).collect()
            }
            (T::Tangents, [_, _]) => {
                let (circle, point) = point_last(&ids);
                // --- conic --- fra et punkt på et kjeglesnitt går det bare én tangent.
                let count = crate::conic::tangent_count(&c.state, point, circle);
                (0..count).map(|index| D::Tangent { point, circle, index }).collect()
            }
            // --- conic ---
            (T::Ellipse, [f1, f2, p]) => {
                vec![D::Conic(crate::ConicDef::EllipsePoint { f1: *f1, f2: *f2, point: *p })]
            }
            (T::Hyperbola, [f1, f2, p]) => {
                vec![D::Conic(crate::ConicDef::HyperbolaPoint { f1: *f1, f2: *f2, point: *p })]
            }
            (T::Parabola, [_, _]) => {
                let (directrix, focus) = point_last(&ids);
                vec![D::Conic(crate::ConicDef::Parabola { focus, directrix })]
            }
            (T::ConicFivePoints, ids) => {
                let points = ids
                    .try_into()
                    .map_err(|_| GeoError::InvalidDefinition("verktøyet mangler valg"))?;
                vec![D::Conic(crate::ConicDef::FivePoints { points })]
            }
            // --- locus ---
            (T::Locus, [point, driver]) => vec![D::Locus { point: *point, driver: *driver }],
            // --- dynamics ---
            (T::Centroid, [polygon]) => {
                vec![D::Shape(ShapeDef::CentroidPolygon { polygon: *polygon })]
            }
            (T::Centroid, [a, b, p]) => {
                vec![D::Shape(ShapeDef::Centroid { points: [*a, *b, *p] })]
            }
            (T::Median, [a, b, p]) => vec![D::Shape(ShapeDef::Median { points: [*a, *b, *p] })],
            (T::Circumcenter, [a, b, p]) => {
                vec![D::Shape(ShapeDef::Circumcenter { points: [*a, *b, *p] })]
            }
            (T::Incenter, [a, b, p]) => {
                vec![D::Shape(ShapeDef::Incenter { points: [*a, *b, *p] })]
            }
            (T::Incircle, [a, b, p]) => {
                vec![D::Shape(ShapeDef::Incircle { points: [*a, *b, *p] })]
            }
            (T::Arc, [a, b, p]) => vec![D::Shape(ShapeDef::Arc { points: [*a, *b, *p] })],
            (T::Sector, [a, b, p]) => vec![D::Shape(ShapeDef::Sector { points: [*a, *b, *p] })],
            (T::ArcThrough, [a, b, p]) => {
                vec![D::Shape(ShapeDef::ArcThrough { points: [*a, *b, *p] })]
            }
            (T::SectorThrough, [a, b, p]) => {
                vec![D::Shape(ShapeDef::SectorThrough { points: [*a, *b, *p] })]
            }
            (T::Semicircle, [a, b]) => {
                vec![D::Shape(ShapeDef::Semicircle { points: [*a, *b] })]
            }
            (T::Compass, [segment, center]) => {
                vec![D::Shape(ShapeDef::CompassSegment { segment: *segment, center: *center })]
            }
            (T::Compass, [a, b, m]) => {
                vec![D::Shape(ShapeDef::Compass { points: [*a, *b, *m] })]
            }
            (T::Polygon, _) => {
                let mut definitions = vec![D::Polygon { points: ids.clone() }];
                for (i, a) in ids.iter().enumerate() {
                    let b = ids[(i + 1) % ids.len()];
                    let drawn = c.objects().any(|o| {
                        matches!(o.definition, D::Segment { a: p, b: q }
                            if (p, q) == (*a, b) || (p, q) == (b, *a))
                    });
                    if !drawn {
                        definitions.push(D::Segment { a: *a, b });
                    }
                }
                definitions
            }
            (T::RegularPolygon, [a, b]) => {
                let n = c.eval(&value()?)?;
                if n.fract() != 0.0 || !(3.0..=360.0).contains(&n) {
                    return Err(GeoError::InvalidDefinition(
                        "antall hjørner må være et heltall fra 3 til 360",
                    ));
                }
                let n = n as u32;
                let polygon = c.add(D::RegularPolygon { a: *a, b: *b, n })?;
                created.push(polygon);
                (2..n as usize).map(|index| D::PolygonVertex { polygon, index }).collect()
            }
            (T::CircleCenterPoint, [center, through]) => {
                vec![D::CircleCenterPoint { center: *center, through: *through }]
            }
            (T::CircleCenterRadius, [center]) => {
                vec![D::CircleCenterRadius { center: *center, radius: value()? }]
            }
            (T::Circle3Points, [a, b, p]) => vec![D::CircleThreePoints { a: *a, b: *b, c: *p }],
            (T::Angle, [a, v, b]) => vec![D::Angle { a: *a, vertex: *v, c: *b }],
            (T::Distance, [a, b]) => vec![D::Distance { a: *a, b: *b }],
            (T::Area, [object]) => vec![D::Area { object: *object }],
            (T::Slope, [line]) => vec![D::Slope { line: *line }],
            (T::Reflect, [object, mirror]) => {
                vec![D::Reflect { object: *object, mirror: *mirror }]
            }
            (T::Rotate, [object, center]) => {
                vec![D::Rotate { object: *object, center: *center, angle: value()? }]
            }
            (T::Translate, [object, vector]) => {
                vec![D::Translate { object: *object, vector: *vector }]
            }
            (T::Dilate, [object, center]) => {
                vec![D::Dilate { object: *object, center: *center, factor: value()? }]
            }
            _ => return Err(GeoError::InvalidDefinition("verktøyet mangler valg")),
        };
        for definition in definitions {
            created.extend(c.add_with_companions(None, definition)?);
        }
        Ok(created)
    }

    // --- dynamics ---
    /// Teksten i punktet som er valgt, eller på stedet det ble klikket.
    fn build_text(&self, c: &mut Construction) -> Result<Vec<ObjectId>, GeoError> {
        let missing = GeoError::InvalidDefinition("verktøyet mangler en verdi");
        let (Some(pick), Some(text @ Expr::Text(written))) = (self.picks.first(), &self.value)
        else {
            return Err(missing);
        };
        if written.trim().is_empty() {
            return Err(GeoError::InvalidDefinition("teksten er tom"));
        }
        let at = match &pick.choice {
            Choice::Existing(id) => {
                Expr::symbol(c.get(*id).ok_or(GeoError::UnknownObject(*id))?.name.clone())
            }
            Choice::New(_) => {
                let round = |v: f64| (v * 100.0).round() / 100.0;
                Expr::Tuple(vec![
                    literal(round(pick.position.x))?,
                    literal(round(pick.position.y))?,
                ])
            }
        };
        c.input(Expr::call(commands::norwegian(Op::Text(TextOp::Plain)), vec![text.clone(), at]))
    }

    /// Gummistrikk: formene verktøyet ville laget hvis det ble klikket ved `mouse`, eller en
    /// skisse av valgene så langt. Konstruksjonen endres ikke.
    pub fn preview(&self, c: &Construction, mouse: Point2, tolerance: f64) -> Vec<GeoPrimitive> {
        let mut session = self.clone();
        session.forget_deleted(c);
        let mut closing = false;
        if let Some(slot) = session.tool.slot(&session.picks)
            && let Some(pick) = resolve_world(c, slot, mouse, tolerance, session.view)
        {
            if session.closes_polygon(&pick, mouse, tolerance) {
                closing = true;
            } else if !session.repeats(&pick, tolerance) {
                session.picks.push(pick);
            }
        }
        let complete = closing
            || (session.tool.slot(&session.picks).is_none()
                && (!session.tool.needs_value() || session.value.is_some()));

        let mut out = Vec::new();
        if complete && !session.picks.is_empty() {
            let mut scratch = c.scratch();
            if let Ok(created) = session.build(&mut scratch, mouse) {
                out.extend(created.iter().filter_map(|id| scratch.get(*id)).filter_map(primitive));
            }
        } else {
            out = session.sketch(c);
        }
        for p in &mut out {
            p.id = None;
            p.label = None;
        }
        primitives::sort(&mut out);
        out
    }

    /// Nye punkter og en strek gjennom punktvalgene.
    fn sketch(&self, c: &Construction) -> Vec<GeoPrimitive> {
        let ghost = |shape: Shape, kind: ObjectKind| GeoPrimitive {
            id: None,
            shape,
            label: None,
            style: Style::for_kind(kind, true),
        };
        let mut out: Vec<GeoPrimitive> = self
            .picks
            .iter()
            .filter(|p| matches!(p.choice, Choice::New(_)))
            .map(|p| ghost(Shape::Point { position: p.position }, ObjectKind::Point))
            .collect();
        let positions: Vec<Point2> = self
            .picks
            .iter()
            .filter(|p| p.kind == ObjectKind::Point)
            .map(|p| match p.choice {
                Choice::Existing(id) => {
                    c.value(id).and_then(|v| v.as_point()).unwrap_or(p.position)
                }
                Choice::New(_) => p.position,
            })
            .collect();
        if self.tool == Tool::Polygon && positions.len() >= 3 {
            out.push(ghost(Shape::Polygon { points: positions }, ObjectKind::Polygon));
        } else {
            out.extend(
                positions
                    .windows(2)
                    .map(|w| ghost(Shape::Segment { from: w[0], to: w[1] }, ObjectKind::Segment)),
            );
        }
        out
    }
}
