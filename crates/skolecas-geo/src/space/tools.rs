//! Klikkverktøyene i 3D-visningen. Visningen finner hva pekeren traff og hvor strålen møter
//! xy-planet; her avgjøres hva klikkene lager. Nye punkter opprettes først når verktøyet har alt
//! det trenger, og hele resultatet blir ett angresteg.

use skolecas_expr::Expr;
use skolecas_expr::commands::{self, MeasureOp, Op, SpaceOp};
use skolecas_expr::msg;

use crate::picks::{Clicks, Picked, Rules};
use crate::{Construction, Definition, GeoError, ObjectId, ObjectKind, ToolOutcome};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceTool {
    Point,
    /// Linje gjennom to punkter.
    Line,
    /// Plan gjennom tre punkter.
    Plane,
    /// Kule med sentrum gjennom et punkt.
    Sphere,
    /// Grunnflate (en mangekant, eller hjørner avsluttet på det første) og høyde.
    Prism,
    Pyramid,
    Intersect,
    Distance,
    Volume,
}

/// Et klikk i rommet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpaceClick {
    pub target: Option<ObjectId>,
    /// Der pekerstrålen møter xy-planet.
    pub ground: Option<[f64; 2]>,
    /// Hvor nær et nytt punkt må være det første for å lukke en grunnflate.
    pub tolerance: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Pick {
    Existing(ObjectId),
    /// En mangekant som er hele grunnflaten.
    Base(ObjectId),
    New([f64; 2]),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpaceToolSession {
    tool: SpaceTool,
    clicks: Clicks<Pick>,
}

impl Picked for Pick {
    fn existing(&self) -> Option<ObjectId> {
        match self {
            Pick::Existing(id) | Pick::Base(id) => Some(*id),
            Pick::New(_) => None,
        }
    }

    fn alive(&self, c: &Construction) -> bool {
        self.existing().is_none_or(|id| c.get(id).is_some())
    }

    fn create(&self, c: &mut Construction) -> Result<ObjectId, GeoError> {
        match self {
            Pick::Existing(id) | Pick::Base(id) => Ok(*id),
            Pick::New([x, y]) => c.add(Definition::Expression(super::point_expr([*x, *y, 0.0])?)),
        }
    }

    fn distance(&self, other: &Self) -> f64 {
        match (self, other) {
            (Pick::New(a), Pick::New(b)) => (a[0] - b[0]).hypot(a[1] - b[1]),
            _ => f64::INFINITY,
        }
    }
}

fn is_point(k: ObjectKind) -> bool {
    matches!(k, ObjectKind::Point | ObjectKind::Point3)
}

fn is_flat_or_line(k: ObjectKind) -> bool {
    k.is_straight() || matches!(k, ObjectKind::Line3 | ObjectKind::Segment3 | ObjectKind::Plane)
}

impl SpaceTool {
    fn takes_base(self) -> bool {
        matches!(self, SpaceTool::Prism | SpaceTool::Pyramid)
    }
}

impl Rules for SpaceTool {
    type Pick = Pick;
    type At = ();

    fn wants_more(&self, picks: &[Pick]) -> bool {
        use SpaceTool as T;
        let needed = match self {
            T::Point | T::Volume => 1,
            T::Line | T::Sphere | T::Intersect | T::Distance => 2,
            T::Plane => 3,
            // Hjørnene avsluttes på det første, med mindre en mangekant er hele grunnflaten.
            T::Prism | T::Pyramid => {
                return !matches!(picks.first(), Some(Pick::Base(_)));
            }
        };
        picks.len() < needed
    }

    /// Prismet og pyramiden trenger en høyde.
    fn needs_value(&self) -> bool {
        self.takes_base()
    }

    fn build(
        &self,
        c: &mut Construction,
        clicks: &Clicks<Pick>,
        (): (),
    ) -> Result<Vec<ObjectId>, GeoError> {
        use SpaceTool as T;
        let mut created = Vec::new();
        let mut args = Vec::new();
        for id in clicks.picks.create(c, &mut created)? {
            let name = c.get(id).ok_or(GeoError::UnknownObject(id))?.name.clone();
            args.push(Expr::symbol(name));
        }
        args.extend(clicks.value.clone());
        let command = match self {
            T::Point => return Ok(created),
            T::Line => Op::Space(SpaceOp::Line),
            T::Plane => Op::Space(SpaceOp::Plane),
            T::Sphere => Op::Space(SpaceOp::Sphere),
            T::Prism => Op::Space(SpaceOp::Prism),
            T::Pyramid => Op::Space(SpaceOp::Pyramid),
            T::Intersect => Op::Space(SpaceOp::Intersect),
            T::Distance => Op::Measure(MeasureOp::Distance),
            T::Volume => Op::Measure(MeasureOp::Volume),
        };
        let ids = c.input(Expr::call(commands::norwegian(command), args))?;
        // Skjæringer som ikke finnes, etterlater ingenting.
        if *self == T::Intersect
            && ids.iter().all(|id| c.value(*id).is_none_or(|v| !v.is_defined()))
        {
            return Err(GeoError::InvalidDefinition(msg!("space.noIntersection")));
        }
        created.extend(ids);
        Ok(created)
    }
}

impl SpaceToolSession {
    pub fn new(tool: SpaceTool) -> Self {
        SpaceToolSession { tool, clicks: Clicks::default() }
    }

    pub fn tool(&self) -> SpaceTool {
        self.tool
    }

    pub fn pick_count(&self) -> usize {
        self.clicks.picks.len()
    }

    /// Eksisterende objekter som er valgt (til utheving).
    pub fn selected(&self) -> Vec<ObjectId> {
        self.clicks.picks.selected()
    }

    /// Punkter i xy-planet som blir opprettet når verktøyet fullføres.
    pub fn pending(&self) -> Vec<[f64; 2]> {
        self.clicks
            .picks
            .iter()
            .filter_map(|p| match p {
                Pick::New(at) => Some(*at),
                Pick::Existing(_) | Pick::Base(_) => None,
            })
            .collect()
    }

    pub fn awaiting_value(&self) -> bool {
        self.clicks.awaiting_value(&self.tool)
    }

    pub fn click(
        &mut self,
        c: &mut Construction,
        click: SpaceClick,
    ) -> Result<ToolOutcome, GeoError> {
        use SpaceTool as T;
        self.clicks.forget_deleted(c);
        if self.awaiting_value() {
            return Ok(ToolOutcome::Ignored);
        }
        let target = click.target.and_then(|id| c.get(id)).map(|o| (o.id, o.kind));
        let existing = |ok: fn(ObjectKind) -> bool| {
            target.filter(|(_, k)| ok(*k)).map(|(id, _)| Pick::Existing(id))
        };
        let point = || existing(is_point).or(click.ground.map(Pick::New));
        let picks = &self.clicks.picks;
        let pick = match self.tool {
            T::Point if existing(is_point).is_some() => None,
            T::Point => click.ground.map(Pick::New),
            T::Line | T::Plane | T::Sphere => point(),
            T::Prism | T::Pyramid => target
                .filter(|(_, k)| matches!(k, ObjectKind::Polygon | ObjectKind::Polygon3))
                .filter(|_| picks.is_empty())
                .map(|(id, _)| Pick::Base(id))
                .or_else(point),
            T::Intersect => existing(|k| is_flat_or_line(k) || k == ObjectKind::Sphere),
            T::Distance => existing(|k| is_point(k) || is_flat_or_line(k)),
            T::Volume => existing(|k| matches!(k, ObjectKind::Solid | ObjectKind::Sphere)),
        };
        let Some(pick) = pick else { return Ok(ToolOutcome::Ignored) };
        // Klikk på første hjørne lukker grunnflaten.
        if self.tool.takes_base()
            && picks.len() >= 3
            && picks.first().is_some_and(|first| first.same(&pick, click.tolerance))
        {
            return self.clicks.close(c, &self.tool, ());
        }
        self.clicks.accept(c, &self.tool, pick, click.tolerance, ())
    }

    /// Oppgi høyden et prisme eller en pyramide venter på. Ved feil beholdes klikkene.
    pub fn provide_value(
        &mut self,
        c: &mut Construction,
        height: Expr,
    ) -> Result<ToolOutcome, GeoError> {
        self.clicks.forget_deleted(c);
        if !self.awaiting_value() {
            return Err(GeoError::NoPendingValue);
        }
        c.eval(&height)?;
        self.clicks.provide_value(c, &self.tool, height, ())
    }
}
