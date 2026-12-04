//! En pågående bruk av et verktøy på verktøylinja.

use skolecas_expr::Expr;

use super::resolve::{Choice, Pick, intersection_near, resolve_click, resolve_world};
use super::{Click, Tool, ToolOutcome, build};
use crate::picks::{Clicks, Rules};
use crate::primitives::{self, primitive};
use crate::{Construction, GeoError, GeoPrimitive, ObjectId, ObjectKind, Point2, Shape, Style};

/// Toleransen for å treffe igjen et punkt som ikke er opprettet ennå, når kalleren har bestemt
/// målet.
const SAME_POINT: f64 = 1e-9;

/// Verktøyet med det byggingen trenger ved siden av klikkene.
#[derive(Debug, Clone)]
struct Builtin {
    tool: Tool,
    /// `x`-intervallet grafer søkes i.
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

    fn build(
        &self,
        c: &mut Construction,
        clicks: &Clicks<Pick>,
        at: Point2,
    ) -> Result<Vec<ObjectId>, GeoError> {
        build::build(c, self.tool, &clicks.picks, clicks.value.as_ref(), at, self.view)
    }
}

/// En pågående verktøybruk.
#[derive(Debug, Clone)]
pub struct ToolSession {
    rules: Builtin,
    clicks: Clicks<Pick>,
}

impl ToolSession {
    pub fn new(tool: Tool) -> Self {
        ToolSession { rules: Builtin { tool, view: (-50.0, 50.0) }, clicks: Clicks::default() }
    }

    /// `x`-intervallet skjæringer med grafer søkes i, normalt det synlige utsnittet.
    pub fn set_view(&mut self, from: f64, to: f64) {
        if from.is_finite() && to.is_finite() && from < to {
            self.rules.view = (from, to);
        }
    }

    pub fn tool(&self) -> Tool {
        self.rules.tool
    }

    /// Antall registrerte valg.
    pub fn pick_count(&self) -> usize {
        self.clicks.picks.len()
    }

    /// Eksisterende objekter som er valgt så langt (til utheving).
    pub fn selected(&self) -> Vec<ObjectId> {
        self.clicks.picks.selected()
    }

    /// Avbryt og start verktøyet på nytt.
    pub fn reset(&mut self) {
        self.clicks.reset();
    }

    /// Oppgi verdien på forhånd (lengde, radius, vinkel, antall hjørner eller gliderverdi).
    pub fn set_value(&mut self, value: Expr) {
        self.clicks.value = Some(value);
    }

    /// Venter verktøyet på [`Self::provide_value`]?
    pub fn awaiting_value(&self) -> bool {
        self.clicks.awaiting_value(&self.rules)
    }

    /// Håndter et klikk der kalleren har bestemt målet.
    pub fn click(&mut self, c: &mut Construction, click: Click) -> Result<ToolOutcome, GeoError> {
        self.clicks.forget_deleted(c);
        if self.rules.tool == Tool::Slider {
            return self.clicks.finish(c, &self.rules, click.position);
        }
        let Some(slot) = self.rules.tool.slot(&self.clicks.picks) else {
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
        if self.rules.tool == Tool::Slider {
            return self.clicks.finish(c, &self.rules, position);
        }
        // Ett klikk i et kryss er nok for skjæringsverktøyet.
        if self.rules.tool == Tool::Intersect && self.clicks.picks.is_empty() {
            let hits = c.hit_test(position.x, position.y, tolerance);
            if let Some((def, _)) =
                intersection_near(c, &hits, position, tolerance, self.rules.view)
            {
                return c.add(def).map(|id| ToolOutcome::Created(vec![id]));
            }
        }
        let Some(slot) = self.rules.tool.slot(&self.clicks.picks) else {
            return Ok(ToolOutcome::Ignored);
        };
        match resolve_world(c, slot, position, tolerance, self.rules.view) {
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
        self.clicks.forget_deleted(c);
        let at = self.clicks.picks.last().map_or(Point2::new(0.0, 0.0), |p| p.position);
        self.clicks.provide_value(c, &self.rules, value, at)
    }

    fn closes_polygon(&self, pick: &Pick, at: Point2, tolerance: f64) -> bool {
        let picks = &self.clicks.picks;
        self.rules.tool == Tool::Polygon
            && picks.len() >= 3
            && picks.first().is_some_and(|first| match first.choice {
                Choice::Existing(_) => first.choice == pick.choice,
                Choice::New(_) => first.position.distance(at) <= tolerance,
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
            return self.clicks.close(c, &self.rules, at);
        }
        // Et punkt som finnes, er det ingenting å lage av.
        if self.rules.tool == Tool::Point && matches!(pick.choice, Choice::Existing(_)) {
            return Ok(ToolOutcome::Ignored);
        }
        self.clicks.accept(c, &self.rules, pick, tolerance, at)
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
            if session.closes_polygon(&pick, mouse, tolerance) {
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
                    c.value(id).and_then(|v| v.as_point()).unwrap_or(p.position)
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
