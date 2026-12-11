//! Målinger i rommet: `Avstand`, `Vinkel`, `Volum`, `Overflate` og de andre målefunksjonene brukt
//! på 3D-objekter.

use skolecas_expr::Expr;
use skolecas_expr::commands::{self, Op};
use skolecas_space::{
    Plane, Point3, Vec3, angle_between, angle_line_line, angle_line_plane, angle_plane_plane,
    distance_line_line, distance_line_plane, distance_plane_plane, distance_point_line,
    distance_point_plane, distance_point_segment,
};

use super::command::is_space_argument;
use super::value::{self, SpaceValue, Straight};
use crate::construction::State;
use crate::expression::Hook;
use crate::{GeoValue, ObjectKind};

fn is_point(k: ObjectKind) -> bool {
    matches!(k, ObjectKind::Point | ObjectKind::Point3)
}

fn is_straight(k: ObjectKind) -> bool {
    k.is_straight() || matches!(k, ObjectKind::Line3 | ObjectKind::Segment3)
}

/// Gjelder målingen rommet?
pub(crate) fn involves_space(hook: Hook, kinds: &[ObjectKind]) -> bool {
    matches!(hook, Hook::Volume | Hook::SurfaceArea) || kinds.iter().any(|k| k.is_space())
}

/// Kan målingen brukes på objekter av disse typene?
pub(crate) fn accepts(hook: Hook, kinds: &[ObjectKind]) -> bool {
    use ObjectKind as K;
    match (hook, kinds) {
        (Hook::X | Hook::Y | Hook::Z, [k]) => matches!(k, K::Point3 | K::Vector3),
        (Hook::Distance, [a, b]) => {
            let ok = |k: K| is_point(k) || is_straight(k) || k == K::Plane;
            ok(*a) && ok(*b)
        }
        (Hook::Angle, [a, b, c]) => [a, b, c].iter().all(|k| is_point(**k)),
        (Hook::Angle, [a, b]) => {
            let ok = |k: K| matches!(k, K::Vector | K::Vector3 | K::Plane) || is_straight(k);
            ok(*a) && ok(*b)
        }
        (Hook::Area | Hook::Perimeter, [k]) => matches!(k, K::Polygon3 | K::Circle3),
        (Hook::Radius, [k]) => matches!(k, K::Sphere | K::Circle3),
        (Hook::Length, [k]) => matches!(k, K::Segment3 | K::Vector3),
        (Hook::Volume | Hook::SurfaceArea, [k]) => matches!(k, K::Solid | K::Sphere),
        _ => false,
    }
}

/// Er kallet en vinkel mellom objekter i rommet? Slike tall vises som vinkler.
pub(super) fn is_angle(state: &State, name: &str, args: &[Expr]) -> bool {
    commands::named(name).any(|c| c.op == Op::Measure(Hook::Angle))
        && args.iter().any(|a| is_space_argument(state, a))
}

/// Et av de tre objektene avstander og vinkler måles mellom.
enum Thing {
    Point(Point3),
    Vector(Vec3),
    Straight(Straight),
    Plane(Plane),
}

fn thing(v: &GeoValue) -> Option<Thing> {
    value::point(v)
        .map(Thing::Point)
        .or_else(|| value::vector(v).map(Thing::Vector))
        .or_else(|| value::straight(v).map(Thing::Straight))
        .or_else(|| value::plane(v).map(Thing::Plane))
}

#[expect(clippy::float_cmp, reason = "et segment har parameteren nøyaktig fra 0 til 1")]
fn point_straight(p: Point3, s: &Straight) -> f64 {
    let t = s.line.parameter_of(p);
    if s.min == 0.0 && s.max == 1.0 {
        distance_point_segment(
            p,
            &skolecas_space::Segment3 { a: s.line.at(0.0), b: s.line.at(1.0) },
        )
    } else if t < s.min {
        p.distance(s.line.at(s.min))
    } else {
        distance_point_line(p, &s.line)
    }
}

/// Linjer og linjestykker måles som hele linjer mot hverandre og mot plan.
fn distance(a: &GeoValue, b: &GeoValue) -> Option<f64> {
    use Thing as T;
    Some(match (thing(a)?, thing(b)?) {
        (T::Point(p), T::Point(q)) => p.distance(q),
        (T::Point(p), T::Straight(s)) | (T::Straight(s), T::Point(p)) => point_straight(p, &s),
        (T::Point(p), T::Plane(e)) | (T::Plane(e), T::Point(p)) => distance_point_plane(p, &e),
        (T::Straight(s), T::Straight(r)) => distance_line_line(&s.line, &r.line),
        (T::Straight(s), T::Plane(e)) | (T::Plane(e), T::Straight(s)) => {
            distance_line_plane(&s.line, &e)
        }
        (T::Plane(e), T::Plane(f)) => distance_plane_plane(&e, &f),
        _ => return None,
    })
}

fn angle(values: &[&GeoValue]) -> Option<f64> {
    use Thing as T;
    match values {
        [a, v, c] => {
            let v = value::point(v)?;
            angle_between(value::point(a)? - v, value::point(c)? - v)
        }
        [a, b] => Some(match (thing(a)?, thing(b)?) {
            (T::Vector(u), T::Vector(v)) => angle_between(u, v)?,
            (T::Straight(s), T::Straight(r)) => angle_line_line(&s.line, &r.line),
            (T::Straight(s), T::Plane(e)) | (T::Plane(e), T::Straight(s)) => {
                angle_line_plane(&s.line, &e)
            }
            (T::Plane(e), T::Plane(f)) => angle_plane_plane(&e, &f),
            (T::Vector(u), T::Plane(e)) | (T::Plane(e), T::Vector(u)) => {
                angle_line_plane(&skolecas_space::Line3::new(e.anchor(), u).ok()?, &e)
            }
            (T::Vector(u), T::Straight(s)) | (T::Straight(s), T::Vector(u)) => {
                angle_line_line(&skolecas_space::Line3::new(s.line.point, u).ok()?, &s.line)
            }
            _ => return None,
        }),
        _ => None,
    }
}

/// Utfør en måling [`accepts`] har godtatt.
pub(crate) fn apply(hook: Hook, values: &[&GeoValue]) -> Option<f64> {
    use SpaceValue as S;
    let space = |v: &GeoValue| match v {
        GeoValue::Space(s) => Some(s.clone()),
        _ => None,
    };
    let one = || space(values.first()?);
    match hook {
        Hook::Distance => distance(values.first()?, values.get(1)?),
        Hook::Angle => angle(values),
        Hook::X | Hook::Y | Hook::Z => {
            let v = values.first()?;
            let p = value::vector(v).or_else(|| value::point(v))?;
            Some(match hook {
                Hook::X => p.x,
                Hook::Y => p.y,
                _ => p.z,
            })
        }
        Hook::Volume => match one()? {
            S::Solid(s) => Some(s.volume()),
            S::Sphere(s) => Some(s.volume()),
            _ => None,
        },
        Hook::SurfaceArea => match one()? {
            S::Solid(s) => Some(s.surface_area()),
            S::Sphere(s) => Some(s.area()),
            _ => None,
        },
        Hook::Area => match one()? {
            S::Circle(c) => Some(c.area()),
            S::Polygon(p) => skolecas_space::Polygon3::new(p).ok().map(|p| p.area()),
            _ => None,
        },
        Hook::Perimeter => match one()? {
            S::Circle(c) => Some(c.circumference()),
            S::Polygon(p) => skolecas_space::Polygon3::new(p).ok().map(|p| p.perimeter()),
            _ => None,
        },
        Hook::Radius => match one()? {
            S::Sphere(s) => Some(s.radius),
            S::Circle(c) => Some(c.radius),
            _ => None,
        },
        Hook::Length => match one()? {
            S::Segment { a, b } => Some(a.distance(b)),
            S::Vector { start, end } => Some(start.distance(end)),
            _ => None,
        },
        Hook::Slope => None,
        // Vektorregningen gjelder planet.
        Hook::Dot | Hook::IsParallel | Hook::IsPerpendicular => None,
    }
}
