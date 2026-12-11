//! En pågående bruk av et verktøy på verktøylinja.

use skolecas_expr::Expr;

use super::resolve::{Choice, Pick, intersection_near, resolve_click, resolve_world};
use super::{Click, NextPick, Slot, Tool, ToolOutcome, build};
use crate::picks::{Clicks, Rules, Session};
use crate::primitives::{self, primitive};
use crate::{Construction, GeoError, GeoPrimitive, ObjectId, ObjectKind, Point2, Shape, Style};

/// Toleransen for å treffe igjen et punkt som ikke er opprettet ennå, når kalleren har bestemt
/// målet.
const SAME_POINT: f64 = 1e-9;

/// `x`-intervallet grafer søkes i før kalleren har oppgitt utsnittet.
pub(crate) const DEFAULT_VIEW: (f64, f64) = (-50.0, 50.0);

/// Det verktøyene i planet bestemmer ut over [`Rules`]; klikkgangen deles.
pub trait PlaneRules: Rules<Pick = Pick, At = Point2> {
    /// `x`-intervallet skjæringer med grafer søkes i, normalt det synlige utsnittet.
    fn view(&self) -> (f64, f64);

    fn set_view(&mut self, view: (f64, f64));

    /// Hva neste klikk kan være. `None` når verktøyet ikke tar flere.
    fn slot(&self, picks: &[Pick]) -> Option<Slot>;

    /// Det et klikk lager uten å bli et valg. `tolerance` er treffradien når kalleren ikke har
    /// bestemt målet.
    fn at_once(
        &self,
        _c: &mut Construction,
        _clicks: &mut Clicks<Pick>,
        _at: Point2,
        _tolerance: Option<f64>,
    ) -> Option<Result<ToolOutcome, GeoError>> {
        None
    }

    /// Avslutter klikket rekken av valg?
    fn closes(&self, _picks: &[Pick], _pick: &Pick, _at: Point2, _tolerance: f64) -> bool {
        false
    }

    /// Er det ingenting å lage av valget?
    fn ignores(&self, _pick: &Pick) -> bool {
        false
    }
}

impl<R: PlaneRules> Session<R> {
    /// Se [`PlaneRules::view`]. Et tomt eller uendelig intervall overses.
    pub fn set_view(&mut self, from: f64, to: f64) {
        if from.is_finite() && to.is_finite() && from < to {
            self.rules.set_view((from, to));
        }
    }

    /// Håndter et klikk der kalleren har bestemt målet.
    pub fn click(&mut self, c: &mut Construction, click: Click) -> Result<ToolOutcome, GeoError> {
        self.clicks.forget_deleted(c);
        if let Some(done) = self.rules.at_once(c, &mut self.clicks, click.position, None) {
            return done;
        }
        let Some(slot) = self.rules.slot(&self.clicks.picks) else {
            return Ok(ToolOutcome::Ignored);
        };
        match resolve_click(c, slot, click) {
            Some(pick) => self.accept(c, pick, click.position, SAME_POINT),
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
        self.clicks.forget_deleted(c);
        if let Some(done) = self.rules.at_once(c, &mut self.clicks, position, Some(tolerance)) {
            return done;
        }
        let Some(slot) = self.rules.slot(&self.clicks.picks) else {
            return Ok(ToolOutcome::Ignored);
        };
        match resolve_world(c, slot, position, tolerance, self.rules.view()) {
            Some(pick) => self.accept(c, pick, position, tolerance),
            None => Ok(ToolOutcome::Ignored),
        }
    }

    fn accept(
        &mut self,
        c: &mut Construction,
        pick: Pick,
        at: Point2,
        tolerance: f64,
    ) -> Result<ToolOutcome, GeoError> {
        if self.rules.closes(&self.clicks.picks, &pick, at, tolerance) {
            return self.clicks.close(c, &self.rules, at);
        }
        if self.rules.ignores(&pick) {
            return Ok(ToolOutcome::Ignored);
        }
        self.clicks.accept(c, &self.rules, pick, tolerance, at)
    }
}

/// Et verktøy på verktøylinja med det byggingen trenger ved siden av klikkene.
#[derive(Debug, Clone)]
pub struct Builtin {
    tool: Tool,
    view: (f64, f64),
}

impl Rules for Builtin {
    type Pick = Pick;
    /// Der det siste klikket var.
    type At = Point2;

    fn wants_more(&self, picks: &[Pick]) -> bool {
        self.tool.slot(picks).is_some()
    }

    fn needs_value(&self) -> bool {
        self.tool.needs_value()
    }

    fn at_value(&self, picks: &[Pick]) -> Point2 {
        picks.last().map_or(Point2::new(0.0, 0.0), |p| p.position)
    }

    fn build(
        &self,
        c: &mut Construction,
        clicks: &Clicks<Pick>,
        at: Point2,
    ) -> Result<Vec<ObjectId>, GeoError> {
        build::build(c, self.tool, &clicks.picks, clicks.value.as_ref(), at, self.view)
    }
}

impl PlaneRules for Builtin {
    fn view(&self) -> (f64, f64) {
        self.view
    }

    fn set_view(&mut self, view: (f64, f64)) {
        self.view = view;
    }

    fn slot(&self, picks: &[Pick]) -> Option<Slot> {
        self.tool.slot(picks)
    }

    fn at_once(
        &self,
        c: &mut Construction,
        clicks: &mut Clicks<Pick>,
        at: Point2,
        tolerance: Option<f64>,
    ) -> Option<Result<ToolOutcome, GeoError>> {
        if self.tool == Tool::Slider {
            return Some(clicks.finish(c, self, at));
        }
        // Ett klikk i et kryss er nok for skjæringsverktøyet.
        if self.tool != Tool::Intersect || !clicks.picks.is_empty() {
            return None;
        }
        let tolerance = tolerance?;
        let hits = c.hit_test(at.x, at.y, tolerance);
        let (definition, _) = intersection_near(c, &hits, at, tolerance, self.view)?;
        Some(c.add(definition).map(|id| ToolOutcome::Created(vec![id])))
    }

    fn closes(&self, picks: &[Pick], pick: &Pick, at: Point2, tolerance: f64) -> bool {
        self.tool == Tool::Polygon
            && picks.len() >= 3
            && picks.first().is_some_and(|first| match first.choice {
                Choice::Existing(_) => first.choice == pick.choice,
                Choice::New(_) => first.position.distance(at) <= tolerance,
            })
    }

    fn ignores(&self, pick: &Pick) -> bool {
        // Et punkt som finnes, er det ingenting å lage av.
        self.tool == Tool::Point && matches!(pick.choice, Choice::Existing(_))
    }
}

/// En pågående bruk av et verktøy på verktøylinja.
pub type ToolSession = Session<Builtin>;

impl Session<Builtin> {
    pub fn new(tool: Tool) -> Self {
        Session::start(Builtin { tool, view: DEFAULT_VIEW })
    }

    pub fn tool(&self) -> Tool {
        self.rules.tool
    }

    /// Hva neste valg bør være; `None` når verktøyet ikke tar flere.
    pub fn next_pick(&self) -> Option<NextPick> {
        self.rules.tool.slot(&self.clicks.picks).map(NextPick::from)
    }

    /// Oppgi verdien på forhånd (lengde, radius, vinkel, antall hjørner eller gliderverdi).
    pub fn set_value(&mut self, value: Expr) {
        self.clicks.value = Some(value);
    }

    /// Gummistrikk: formene verktøyet ville laget hvis det ble klikket ved `mouse`, eller en
    /// skisse av valgene så langt. Konstruksjonen endres ikke.
    pub fn preview(&self, c: &Construction, mouse: Point2, tolerance: f64) -> Vec<GeoPrimitive> {
        let mut session = self.clone();
        session.clicks.forget_deleted(c);
        let mut closing = false;
        if let Some(slot) = session.rules.tool.slot(&session.clicks.picks)
            && let Some(pick) = resolve_world(c, slot, mouse, tolerance, session.rules.view)
        {
            if session.rules.closes(&session.clicks.picks, &pick, mouse, tolerance) {
                closing = true;
            } else if !session.clicks.picks.repeats(&pick, tolerance) {
                session.clicks.picks.push(pick);
            }
        }
        let complete = closing
            || (!session.rules.wants_more(&session.clicks.picks)
                && (!session.rules.needs_value() || session.clicks.value.is_some()));

        let mut out = Vec::new();
        if complete && !session.clicks.picks.is_empty() {
            let mut scratch = c.scratch();
            if let Ok(created) = session.rules.build(&mut scratch, &session.clicks, mouse) {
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
            .clicks
            .picks
            .iter()
            .filter(|p| matches!(p.choice, Choice::New(_)))
            .map(|p| ghost(Shape::Point { position: p.position }, ObjectKind::Point))
            .collect();
        let positions: Vec<Point2> = self
            .clicks
            .picks
            .iter()
            .filter(|p| p.kind == ObjectKind::Point)
            .map(|p| match p.choice {
                Choice::Existing(id) => {
                    c.value(id).and_then(crate::GeoValue::as_point).unwrap_or(p.position)
                }
                Choice::New(_) => p.position,
            })
            .collect();
        if self.rules.tool == Tool::Polygon && positions.len() >= 3 {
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
