//! Klikkverktøyene i 3D-visningen. Visningen finner hva pekeren traff og hvor strålen møter
//! xy-planet; her avgjøres hva klikkene lager. Nye punkter opprettes først når verktøyet har alt
//! det trenger, og hele resultatet blir ett angresteg.

use skolecas_expr::Expr;
use skolecas_expr::commands::{self, MeasureOp, Op, SpaceOp};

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
enum Pick {
    Existing(ObjectId),
    New([f64; 2]),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpaceToolSession {
    tool: SpaceTool,
    picks: Vec<Pick>,
    awaiting: bool,
}

fn is_point(k: ObjectKind) -> bool {
    matches!(k, ObjectKind::Point | ObjectKind::Point3)
}

fn is_flat_or_line(k: ObjectKind) -> bool {
    k.is_straight() || matches!(k, ObjectKind::Line3 | ObjectKind::Segment3 | ObjectKind::Plane)
}

impl SpaceToolSession {
    pub fn new(tool: SpaceTool) -> Self {
        SpaceToolSession { tool, picks: Vec::new(), awaiting: false }
    }

    pub fn tool(&self) -> SpaceTool {
        self.tool
    }

    pub fn pick_count(&self) -> usize {
        self.picks.len()
    }

    /// Eksisterende objekter som er valgt (til utheving).
    pub fn selected(&self) -> Vec<ObjectId> {
        self.picks
            .iter()
            .filter_map(|p| match p {
                Pick::Existing(id) => Some(*id),
                Pick::New(_) => None,
            })
            .collect()
    }

    /// Punkter i xy-planet som blir opprettet når verktøyet fullføres.
    pub fn pending(&self) -> Vec<[f64; 2]> {
        self.picks
            .iter()
            .filter_map(|p| match p {
                Pick::New(at) => Some(*at),
                Pick::Existing(_) => None,
            })
            .collect()
    }

    pub fn awaiting_value(&self) -> bool {
        self.awaiting
    }

    fn forget_deleted(&mut self, c: &Construction) {
        let alive = |p: &Pick| match p {
            Pick::Existing(id) => c.get(*id).is_some(),
            Pick::New(_) => true,
        };
        if !self.picks.iter().all(alive) {
            self.picks.clear();
            self.awaiting = false;
        }
    }

    pub fn click(
        &mut self,
        c: &mut Construction,
        click: SpaceClick,
    ) -> Result<ToolOutcome, GeoError> {
        use SpaceTool as T;
        self.forget_deleted(c);
        if self.awaiting {
            return Ok(ToolOutcome::Ignored);
        }
        let target = click.target.and_then(|id| c.get(id)).map(|o| (o.id, o.kind));
        let existing = |ok: fn(ObjectKind) -> bool| {
            target.filter(|(_, k)| ok(*k)).map(|(id, _)| Pick::Existing(id))
        };
        let point = || existing(is_point).or(click.ground.map(Pick::New));
        let pick = match self.tool {
            T::Point if existing(is_point).is_some() => None,
            T::Point => click.ground.map(Pick::New),
            T::Line | T::Plane | T::Sphere => point(),
            T::Prism | T::Pyramid => {
                let polygon = existing(|k| matches!(k, ObjectKind::Polygon | ObjectKind::Polygon3));
                match polygon.filter(|_| self.picks.is_empty()) {
                    Some(polygon) => {
                        self.picks.push(polygon);
                        self.awaiting = true;
                        return Ok(ToolOutcome::NeedsValue);
                    }
                    None => point(),
                }
            }
            T::Intersect => existing(|k| is_flat_or_line(k) || k == ObjectKind::Sphere),
            T::Distance => existing(|k| is_point(k) || is_flat_or_line(k)),
            T::Volume => existing(|k| matches!(k, ObjectKind::Solid | ObjectKind::Sphere)),
        };
        let Some(pick) = pick else { return Ok(ToolOutcome::Ignored) };
        let same = |a: &Pick| match (a, &pick) {
            (Pick::Existing(a), Pick::Existing(b)) => a == b,
            (Pick::New(a), Pick::New(b)) => (a[0] - b[0]).hypot(a[1] - b[1]) <= click.tolerance,
            _ => false,
        };
        // Klikk på første hjørne lukker grunnflaten.
        if matches!(self.tool, T::Prism | T::Pyramid)
            && self.picks.len() >= 3
            && self.picks.first().is_some_and(same)
        {
            self.awaiting = true;
            return Ok(ToolOutcome::NeedsValue);
        }
        if self.picks.iter().any(same) {
            return Ok(ToolOutcome::Ignored);
        }
        self.picks.push(pick);
        let needed = match self.tool {
            T::Point | T::Volume => 1,
            T::Line | T::Sphere | T::Intersect | T::Distance => 2,
            T::Plane => 3,
            T::Prism | T::Pyramid => usize::MAX,
        };
        if self.picks.len() < needed {
            return Ok(ToolOutcome::Pending);
        }
        let result = self.finish(c, None);
        self.picks.clear();
        result
    }

    /// Oppgi høyden et prisme eller en pyramide venter på. Ved feil beholdes klikkene.
    pub fn provide_value(
        &mut self,
        c: &mut Construction,
        height: Expr,
    ) -> Result<ToolOutcome, GeoError> {
        self.forget_deleted(c);
        if !self.awaiting {
            return Err(GeoError::NoPendingValue);
        }
        c.eval(&height)?;
        let result = self.finish(c, Some(height));
        if result.is_ok() {
            self.picks.clear();
            self.awaiting = false;
        }
        result
    }

    fn finish(&self, c: &mut Construction, value: Option<Expr>) -> Result<ToolOutcome, GeoError> {
        use SpaceTool as T;
        c.transaction(|c| {
            let mut created = Vec::new();
            let mut args = Vec::new();
            for pick in &self.picks {
                let id = match pick {
                    Pick::Existing(id) => *id,
                    Pick::New([x, y]) => {
                        let expr = super::point_expr([*x, *y, 0.0])?;
                        let id = c.add(Definition::Expression(expr))?;
                        created.push(id);
                        id
                    }
                };
                let name = c.get(id).ok_or(GeoError::UnknownObject(id))?.name.clone();
                args.push(Expr::symbol(name));
            }
            args.extend(value);
            let command = match self.tool {
                T::Point => return Ok(ToolOutcome::Created(created)),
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
            if self.tool == T::Intersect
                && ids.iter().all(|id| c.value(*id).is_none_or(|v| !v.is_defined()))
            {
                return Err(GeoError::InvalidDefinition("fant ingen skjæring"));
            }
            created.extend(ids);
            Ok(ToolOutcome::Created(created))
        })
    }
}
