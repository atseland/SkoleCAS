//! 3D-kommandoene (`Plan(A, B, C)`, `Kule(M, 2)`, `Prisme(poly1, 3)`): typesjekk og utregning.
//! Argumentene er objektnavn, punkter skrevet rett ut (`(1, 2, 3)`) eller tall.

use skolecas_expr::msg;
use std::collections::BTreeSet;

use skolecas_expr::commands::{self, Op, Owner, SpaceOp};
use skolecas_expr::{Expr, eval_f64};
use skolecas_space::{
    Circle3, Cone, Cylinder, Line3, LineLine, LinePlane, LineSphere, Plane, PlanePlane,
    PlaneSphere, Point3, Polygon3, Polyhedron, Regular, SpaceError, Sphere, Vec3, line_line,
    line_plane, line_sphere, plane_plane, plane_sphere,
};

use super::value::{self, Solid, SpaceValue, Straight};
use crate::construction::State;
use crate::expression::{self, Checked, GeoEnv};
use crate::{Dimension, GeoError, GeoValue, ObjectKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cmd {
    Line,
    Segment,
    Vector,
    Midpoint,
    Polygon,
    Normal,
    Plane,
    Sphere,
    Prism,
    Pyramid,
    Platonic(Regular),
    Cylinder,
    Cone,
    Intersect,
}

/// Operasjonen i kommandoregisteret ([`skolecas_expr::commands`]) som utføres her.
fn command(op: SpaceOp) -> Cmd {
    match op {
        SpaceOp::Line => Cmd::Line,
        SpaceOp::Segment => Cmd::Segment,
        SpaceOp::Vector => Cmd::Vector,
        SpaceOp::Midpoint => Cmd::Midpoint,
        SpaceOp::Polygon => Cmd::Polygon,
        SpaceOp::Normal => Cmd::Normal,
        SpaceOp::Intersect => Cmd::Intersect,
        SpaceOp::Plane => Cmd::Plane,
        SpaceOp::Sphere => Cmd::Sphere,
        SpaceOp::Prism => Cmd::Prism,
        SpaceOp::Pyramid => Cmd::Pyramid,
        SpaceOp::Cube => Cmd::Platonic(Regular::Cube),
        SpaceOp::Tetrahedron => Cmd::Platonic(Regular::Tetrahedron),
        SpaceOp::Octahedron => Cmd::Platonic(Regular::Octahedron),
        SpaceOp::Dodecahedron => Cmd::Platonic(Regular::Dodecahedron),
        SpaceOp::Icosahedron => Cmd::Platonic(Regular::Icosahedron),
        SpaceOp::Cylinder => Cmd::Cylinder,
        SpaceOp::Cone => Cmd::Cone,
    }
}

/// 3D-kommandoen med dette navnet.
fn lookup(name: &str) -> Option<Cmd> {
    match commands::find(Owner::Space, name)?.op {
        Op::Space(op) => Some(command(op)),
        _ => None,
    }
}

/// Deles navnet med plangeometrien? Da hører kallet til rommet bare når et av argumentene gjør
/// det.
fn shared(name: &str) -> bool {
    commands::find(Owner::Construction, name).is_some()
}

/// Hører argumentet til rommet?
pub(super) fn is_space_argument(state: &State, arg: &Expr) -> bool {
    match arg {
        Expr::Symbol(name) => state.by_name(name).is_ok_and(|o| o.kind.is_space()),
        Expr::Tuple(items) => items.len() == 3,
        // En romkommando inne i en annen.
        Expr::Call { name, args } => find(state, name, args).is_some(),
        _ => false,
    }
}

/// Kommandoen kallet står for, hvis det er en 3D-kommando.
pub(super) fn find(state: &State, name: &str, args: &[Expr]) -> Option<Cmd> {
    let cmd = lookup(name)?;
    // I rommet er alle navn rommet har, romkommandoer, også de planet deler dem med: det finnes
    // ingen plankonstruksjoner å lese dem som.
    let in_space = state.dimension == Dimension::Space
        && commands::find(Owner::Space, name).is_some_and(|row| row.arity.accepts(args.len()));
    (!shared(name)
        || in_space
        || args.iter().any(|a| is_space_argument(state, a))
        // `Vektor(1, 2, 3)` er en vektor i rommet.
        || (cmd == Cmd::Vector
            && args.len() == 3
            && args.iter().all(|a| type_of(state, a) == Ty::Number)))
    .then_some(cmd)
}

/// Er kallet vektorkommandoen i rommet (`Vektor(1, 2, 3)`, `Vektor(A, B)`)?
pub(super) fn is_vector(state: &State, name: &str, args: &[Expr]) -> bool {
    find(state, name, args) == Some(Cmd::Vector)
}

/// Slaget argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ty {
    Point,
    Vector,
    Straight,
    Plane,
    Sphere,
    Polygon,
    Circle,
    Solid,
    Number,
    Other,
}

fn type_of(state: &State, arg: &Expr) -> Ty {
    use ObjectKind as K;
    match arg {
        Expr::Symbol(name) => match state.by_name(name).map(|o| o.kind) {
            Ok(K::Point | K::Point3) => Ty::Point,
            Ok(K::Vector | K::Vector3) => Ty::Vector,
            Ok(K::Line | K::Segment | K::Ray | K::Line3 | K::Segment3) => Ty::Straight,
            Ok(K::Plane) => Ty::Plane,
            Ok(K::Sphere) => Ty::Sphere,
            Ok(K::Polygon | K::Polygon3) => Ty::Polygon,
            Ok(K::Circle | K::Circle3) => Ty::Circle,
            Ok(K::Solid) => Ty::Solid,
            Ok(K::Number | K::Angle) => Ty::Number,
            Ok(_) => Ty::Other,
            // Ukjente navn meldes av talltolkningen.
            Err(_) => Ty::Number,
        },
        Expr::Tuple(items) if (2..=3).contains(&items.len()) => Ty::Point,
        // En skrevet likning er en form i rommet: `x = 1` er et plan.
        Expr::Equation { .. } => match super::shaped_kind(state, arg) {
            Some(kind) => ty_of_kind(kind),
            None => Ty::Number,
        },
        Expr::Call { .. } => inner(state, arg).map_or(Ty::Number, |(.., kind)| ty_of_kind(kind)),
        _ => Ty::Number,
    }
}

/// Kommandoen et kall inne i en annen romkommando står for, og typen den gir. Der hører også de
/// delte navnene til rommet, så `Plan(A, Linje(B, C))` virker for punkter i planet også.
fn inner<'a>(state: &State, arg: &'a Expr) -> Option<(Cmd, &'a [Expr], ObjectKind)> {
    let Expr::Call { name, args } = arg else { return None };
    let cmd = lookup(name)?;
    let kind = signature(cmd, &types(state, args))?;
    Some((cmd, args, kind))
}

fn ty_of_kind(kind: ObjectKind) -> Ty {
    use ObjectKind as K;
    match kind {
        K::Point3 => Ty::Point,
        K::Vector3 => Ty::Vector,
        K::Line3 | K::Segment3 => Ty::Straight,
        K::Plane => Ty::Plane,
        K::Sphere => Ty::Sphere,
        K::Polygon3 => Ty::Polygon,
        K::Circle3 => Ty::Circle,
        K::Solid => Ty::Solid,
        _ => Ty::Other,
    }
}

/// Typen og foreldrene til et nøstet kall, brukt av målefunksjonene. `None` når uttrykket ikke er
/// en romkommando.
pub(super) fn check_nested(state: &State, arg: &Expr) -> Option<Result<Checked, GeoError>> {
    let Expr::Call { name, args } = arg else { return None };
    find(state, name, args).map(|cmd| check(state, cmd, args))
}

/// Verdien av et nøstet kall.
pub(super) fn evaluate_nested(state: &State, arg: &Expr) -> Option<(ObjectKind, GeoValue)> {
    let (cmd, args, kind) = inner(state, arg)?;
    let value = evaluate(state, cmd, args).map_or(GeoValue::Undefined, GeoValue::Space);
    Some((kind, value))
}

fn types(state: &State, args: &[Expr]) -> Vec<Ty> {
    args.iter().map(|a| type_of(state, a)).collect()
}

/// Typen kommandoen gir for disse argumentene.
fn signature(cmd: Cmd, tys: &[Ty]) -> Option<ObjectKind> {
    use ObjectKind as K;
    use Ty as T;
    let points = |t: &[Ty]| t.iter().all(|t| *t == T::Point);
    Some(match (cmd, tys) {
        (Cmd::Line, [T::Point, T::Point | T::Vector | T::Straight]) => K::Line3,
        (Cmd::Segment, [T::Point, T::Point]) => K::Segment3,
        (Cmd::Vector, [T::Point] | [T::Point, T::Point]) => K::Vector3,
        (Cmd::Vector, [T::Number, T::Number, T::Number]) => K::Vector3,
        (Cmd::Midpoint, [T::Point, T::Point] | [T::Straight]) => K::Point3,
        (Cmd::Polygon, t) if t.len() >= 3 && points(t) => K::Polygon3,
        (Cmd::Normal, [T::Point, T::Plane] | [T::Plane, T::Point]) => K::Line3,
        (Cmd::Plane, [T::Point, T::Point, T::Point]) => K::Plane,
        (Cmd::Plane, [T::Point, T::Vector | T::Straight | T::Plane]) => K::Plane,
        (Cmd::Sphere, [T::Point, T::Point | T::Number]) => K::Sphere,
        (Cmd::Prism | Cmd::Pyramid, [T::Polygon, T::Point | T::Number]) => K::Solid,
        (Cmd::Prism | Cmd::Pyramid, [base @ .., T::Point | T::Number])
            if base.len() >= 3 && points(base) =>
        {
            K::Solid
        }
        (Cmd::Platonic(_), [T::Point, T::Point | T::Number] | [T::Point, T::Point, T::Point]) => {
            K::Solid
        }
        (Cmd::Cylinder | Cmd::Cone, [T::Point, T::Point, T::Number] | [T::Circle, T::Number]) => {
            K::Solid
        }
        (Cmd::Intersect, [T::Straight, T::Straight]) => K::Point3,
        (Cmd::Intersect, [T::Straight, T::Plane] | [T::Plane, T::Straight]) => K::Point3,
        (Cmd::Intersect, [T::Plane, T::Plane]) => K::Line3,
        (Cmd::Intersect, [T::Plane, T::Sphere] | [T::Sphere, T::Plane]) => K::Circle3,
        (Cmd::Intersect, [T::Straight, T::Sphere, T::Number]) => K::Point3,
        (Cmd::Intersect, [T::Sphere, T::Straight, T::Number]) => K::Point3,
        _ => return None,
    })
}

/// Skjæringen mellom en rett kurve og en kule uten nummer: to punkter.
pub(super) fn needs_index(state: &State, name: &str, args: &[Expr]) -> bool {
    find(state, name, args) == Some(Cmd::Intersect)
        && matches!(
            types(state, args).as_slice(),
            [Ty::Straight, Ty::Sphere] | [Ty::Sphere, Ty::Straight]
        )
}

pub(super) fn check(state: &State, cmd: Cmd, args: &[Expr]) -> Result<Checked, GeoError> {
    let tys = types(state, args);
    let mut parents = BTreeSet::new();
    for (arg, ty) in args.iter().zip(&tys) {
        // Det indre kallet sjekkes for seg, og foreldrene hans blir våre. Det samme gjelder en
        // skrevet likning, som leses i rommet.
        if let Some(nested) = match arg {
            Expr::Call { name, args } => inner(state, arg)
                .map(|(cmd, args, _)| check(state, cmd, args))
                .or_else(|| find(state, name, args).map(|cmd| check(state, cmd, args))),
            Expr::Equation { .. } => super::check(state, arg),
            _ => None,
        } {
            parents.extend(nested?.parents);
            continue;
        }
        match (arg, ty) {
            (Expr::Symbol(name), Ty::Other) => {
                let object = state.by_name(name)?;
                return Err(GeoError::WrongType { name: name.clone(), found: object.kind });
            }
            (Expr::Symbol(name), ty) if *ty != Ty::Number => {
                parents.insert(state.by_name(name)?.id);
            }
            (Expr::Tuple(items), _) => {
                for item in items {
                    expression::walk(state, item, &[], &mut parents)?;
                }
            }
            (other, _) => expression::walk(state, other, &[], &mut parents)?,
        }
    }
    let kind =
        signature(cmd, &tys).ok_or(GeoError::InvalidDefinition(msg!("space.commandMismatch")))?;
    Ok(Checked { kind, parents: parents.into_iter().collect() })
}

/// Oppslag av argumentverdier.
struct Args<'a> {
    state: &'a State,
    args: &'a [Expr],
    /// Verdiene av argumentene som selv er kommandoer.
    nested: Vec<Option<GeoValue>>,
}

impl Args<'_> {
    fn object(&self, i: usize) -> Option<&GeoValue> {
        match self.args.get(i)? {
            Expr::Symbol(name) => self.state.by_name(name).ok().map(|o| &o.value),
            Expr::Call { .. } | Expr::Equation { .. } => self.nested.get(i)?.as_ref(),
            _ => None,
        }
    }

    fn point(&self, i: usize) -> Option<Point3> {
        match self.args.get(i)? {
            Expr::Tuple(items) => value::eval_triple(items, &GeoEnv::new(self.state)),
            _ => value::point(self.object(i)?),
        }
    }

    fn points(&self, to: usize) -> Option<Vec<Point3>> {
        (0..to).map(|i| self.point(i)).collect()
    }

    fn number(&self, i: usize) -> Option<f64> {
        eval_f64(self.args.get(i)?, &GeoEnv::new(self.state)).ok().filter(|v| v.is_finite())
    }

    fn straight(&self, i: usize) -> Option<Straight> {
        value::straight(self.object(i)?)
    }

    fn plane(&self, i: usize) -> Option<Plane> {
        value::plane(self.object(i)?)
    }

    fn sphere(&self, i: usize) -> Option<Sphere> {
        value::sphere(self.object(i)?)
    }
}

/// Normalen til grunnflaten, valgt så en positiv høyde går oppover.
fn upward(normal: Vec3) -> Vec3 {
    if normal.z < 0.0 { -normal } else { normal }
}

fn prism_or_pyramid(a: &Args<'_>, tys: &[Ty], pyramid: bool) -> Option<Polyhedron> {
    let last = tys.len() - 1;
    let base = if tys[0] == Ty::Polygon { value::polygon(a.object(0)?)? } else { a.points(last)? };
    let built: Result<Polyhedron, SpaceError> = if tys[last] == Ty::Number {
        let height = a.number(last)?;
        let normal = upward(Polygon3::new(base.clone()).ok()?.plane().ok()?.unit_normal());
        if pyramid {
            let sum = base.iter().fold(Vec3::ZERO, |acc, &p| acc + p);
            Polyhedron::pyramid(&base, sum / base.len() as f64 + normal * height)
        } else {
            Polyhedron::prism(&base, normal * height)
        }
    } else {
        let top = a.point(last)?;
        if pyramid {
            Polyhedron::pyramid(&base, top)
        } else {
            Polyhedron::prism(&base, top - *base.first()?)
        }
    };
    built.ok()
}

fn platonic(a: &Args<'_>, tys: &[Ty], kind: Regular) -> Option<Polyhedron> {
    let first = a.point(0)?;
    if tys.get(1) == Some(&Ty::Number) {
        return Polyhedron::regular(kind, first, a.number(1)?).ok();
    }
    let second = a.point(1)?;
    let toward = match tys.len() {
        3 => a.point(2)?,
        // Sideflaten legges vannrett og figuren går oppover; en loddrett kant får flaten mot x.
        _ => {
            let side = Vec3::Z.cross(second - first);
            first + side.normalized().unwrap_or(Vec3::X)
        }
    };
    Polyhedron::regular_on_edge(kind, first, second, toward).ok()
}

fn intersect(a: &Args<'_>, tys: &[Ty]) -> Option<SpaceValue> {
    use Ty as T;
    match tys {
        [T::Straight, T::Straight] => {
            let (p, q) = (a.straight(0)?, a.straight(1)?);
            match line_line(&p.line, &q.line) {
                LineLine::Intersect(x) if p.contains(x) && q.contains(x) => {
                    Some(SpaceValue::Point(x))
                }
                _ => None,
            }
        }
        [T::Straight, T::Plane] | [T::Plane, T::Straight] => {
            let (l, p) = if tys[0] == T::Straight { (0, 1) } else { (1, 0) };
            let straight = a.straight(l)?;
            match line_plane(&straight.line, &a.plane(p)?) {
                LinePlane::Point { point, .. } if straight.contains(point) => {
                    Some(SpaceValue::Point(point))
                }
                _ => None,
            }
        }
        [T::Plane, T::Plane] => match plane_plane(&a.plane(0)?, &a.plane(1)?) {
            PlanePlane::Line(line) => Some(SpaceValue::Line(line)),
            _ => None,
        },
        [T::Plane, T::Sphere] | [T::Sphere, T::Plane] => {
            let (p, s) = if tys[0] == T::Plane { (0, 1) } else { (1, 0) };
            let plane = a.plane(p)?;
            match plane_sphere(&plane, &a.sphere(s)?) {
                PlaneSphere::Circle(c) => Some(SpaceValue::Circle(c)),
                PlaneSphere::Tangent(center) => Some(SpaceValue::Circle(Circle3 {
                    center,
                    normal: plane.unit_normal(),
                    radius: 0.0,
                })),
                PlaneSphere::Miss => None,
            }
        }
        [T::Straight, T::Sphere, T::Number] | [T::Sphere, T::Straight, T::Number] => {
            let (l, s) = if tys[0] == T::Straight { (0, 1) } else { (1, 0) };
            let straight = a.straight(l)?;
            let index = a.number(2)?;
            let hit = match (line_sphere(&straight.line, &a.sphere(s)?), index) {
                (LineSphere::Tangent(p), 1.0) => p,
                (LineSphere::Two(p, _), 1.0) => p,
                (LineSphere::Two(_, q), 2.0) => q,
                _ => return None,
            };
            straight.contains(hit).then_some(SpaceValue::Point(hit))
        }
        _ => None,
    }
}

/// Verdien av en 3D-kommando, `None` når den er udefinert for disse verdiene.
pub(super) fn evaluate(state: &State, cmd: Cmd, args: &[Expr]) -> Option<SpaceValue> {
    use Ty as T;
    let tys = types(state, args);
    signature(cmd, &tys)?;
    let nested = args
        .iter()
        .map(|a| match a {
            Expr::Equation { .. } => {
                super::evaluate(state, ObjectKind::Plane, a).map(GeoValue::Space)
            }
            _ => {
                let (cmd, args, _) = inner(state, a)?;
                evaluate(state, cmd, args).map(GeoValue::Space)
            }
        })
        .collect();
    let a = Args { state, args, nested };
    Some(match cmd {
        Cmd::Line => {
            let p = a.point(0)?;
            let line = match tys[1] {
                T::Point => Line3::through(p, a.point(1)?),
                T::Vector => Line3::new(p, value::vector(a.object(1)?)?),
                _ => Line3::new(p, a.straight(1)?.line.dir),
            };
            SpaceValue::Line(line.ok()?)
        }
        Cmd::Segment => {
            let (p, q) = (a.point(0)?, a.point(1)?);
            SpaceValue::Segment { a: p, b: q }
        }
        Cmd::Vector if tys.len() == 1 => SpaceValue::Vector { start: Vec3::ZERO, end: a.point(0)? },
        Cmd::Vector if tys.len() == 3 => SpaceValue::Vector {
            start: Vec3::ZERO,
            end: Vec3::from([a.number(0)?, a.number(1)?, a.number(2)?]),
        },
        Cmd::Vector => SpaceValue::Vector { start: a.point(0)?, end: a.point(1)? },
        Cmd::Midpoint if tys.len() == 1 => {
            let s = a.straight(0)?;
            (s.min.is_finite() && s.max.is_finite()).then_some(())?;
            SpaceValue::Point(s.line.at(f64::midpoint(s.min, s.max)))
        }
        Cmd::Midpoint => SpaceValue::Point(a.point(0)?.midpoint(a.point(1)?)),
        Cmd::Polygon => SpaceValue::Polygon(Polygon3::new(a.points(tys.len())?).ok()?.vertices),
        Cmd::Normal => {
            let (p, plane) = if tys[0] == T::Point { (0, 1) } else { (1, 0) };
            SpaceValue::Line(Line3::new(a.point(p)?, a.plane(plane)?.normal).ok()?)
        }
        Cmd::Plane => {
            let p = a.point(0)?;
            let plane = match tys.get(1)? {
                T::Point => Plane::through_points(p, a.point(1)?, a.point(2)?),
                T::Vector => Plane::point_normal(p, value::vector(a.object(1)?)?),
                T::Straight => {
                    let line = a.straight(1)?.line;
                    Plane::through_points(p, line.point, line.at(1.0))
                }
                _ => Plane::point_normal(p, a.plane(1)?.normal),
            };
            SpaceValue::Plane(plane.ok()?)
        }
        Cmd::Sphere => {
            let center = a.point(0)?;
            let radius = match tys[1] {
                T::Point => center.distance(a.point(1)?),
                _ => a.number(1)?,
            };
            SpaceValue::Sphere(Sphere::new(center, radius).ok()?)
        }
        Cmd::Prism | Cmd::Pyramid => {
            let solid = prism_or_pyramid(&a, &tys, cmd == Cmd::Pyramid)?;
            SpaceValue::Solid(Solid::Polyhedron(solid))
        }
        Cmd::Platonic(kind) => SpaceValue::Solid(Solid::Polyhedron(platonic(&a, &tys, kind)?)),
        Cmd::Cylinder | Cmd::Cone => {
            let (base, axis, radius) = if tys[0] == T::Circle {
                let c = value::circle(a.object(0)?)?;
                (c.center, upward(c.normal) * a.number(1)?, c.radius)
            } else {
                let base = a.point(0)?;
                (base, a.point(1)? - base, a.number(2)?)
            };
            SpaceValue::Solid(if cmd == Cmd::Cylinder {
                Solid::Cylinder(Cylinder::new(base, axis, radius).ok()?)
            } else {
                Solid::Cone(Cone::new(base, axis, radius).ok()?)
            })
        }
        Cmd::Intersect => intersect(&a, &tys)?,
    })
}
