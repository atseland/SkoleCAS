//! Det som kan animeres: en glider mellom grensene, eller et punkt langs det det ligger på.

use skolecas_expr::msg;
use std::f64::consts::TAU;

use crate::construction::literal;
use crate::{Construction, Definition, GeoError, GeoValue, ObjectId, ObjectKind, Point2};

/// Verdiene en bevegelse går gjennom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// Objektet som endres; for et geometrisk sted er det driveren.
    pub driver: ObjectId,
    pub from: f64,
    pub to: f64,
    /// En hel runde av denne lengden ender der den begynte.
    pub period: Option<f64>,
    /// Verdien er en vinkel i radianer.
    pub angle: bool,
}

/// Parametrene til punktene `corners` langs linjen gjennom `origin` med retningen `dir`.
fn span(origin: Point2, dir: (f64, f64), corners: &[Point2]) -> Option<(f64, f64)> {
    let square = dir.0 * dir.0 + dir.1 * dir.1;
    let along = corners
        .iter()
        .map(|p| ((p.x - origin.x) * dir.0 + (p.y - origin.y) * dir.1) / square)
        .collect::<Vec<_>>();
    let low = along.iter().copied().fold(f64::INFINITY, f64::min);
    let high = along.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (low.is_finite() && high.is_finite() && low < high).then_some((low, high))
}

impl Construction {
    /// Hvordan `id` kan animeres. `corners` er hjørnene i utsnittet; de bestemmer hvor langt et
    /// punkt på en linje går.
    pub fn motion(&self, id: ObjectId, corners: &[Point2]) -> Option<Motion> {
        let object = self.get(id)?;
        if let Definition::Locus { driver, .. } = object.definition {
            return self.motion(driver, corners);
        }
        let motion = |from: f64, to: f64, period: Option<f64>, angle: bool| {
            Some(Motion { driver: id, from, to, period, angle })
        };
        if matches!(object.kind, ObjectKind::Number | ObjectKind::Angle)
            && object.parents().is_empty()
        {
            let slider = object.slider?;
            return motion(slider.min, slider.max, None, object.kind == ObjectKind::Angle);
        }
        if object.style.look.fixed {
            return None;
        }
        let carrier = match &object.definition {
            Definition::PointOnObject { object: carrier, .. } => self.value(*carrier)?.clone(),
            Definition::PointAtDistance { .. } => return motion(0.0, TAU, Some(TAU), true),
            Definition::Inline(def) if def.is_point_on_object() => {
                crate::inline::carrier(&self.state, def)?
            }
            _ => return None,
        };
        match carrier {
            GeoValue::Circle { .. } => motion(0.0, TAU, Some(TAU), true),
            GeoValue::Polygon(_) => motion(0.0, 1.0, Some(1.0), false),
            GeoValue::Locus(lines) => {
                motion(0.0, 1.0, crate::polyline::is_closed(&lines).then_some(1.0), false)
            }
            GeoValue::Segment { .. } | GeoValue::Vector { .. } | GeoValue::Arc(_) => {
                motion(0.0, 1.0, None, false)
            }
            GeoValue::Line(l) => {
                let (low, high) = span(l.origin, (l.dir.x, l.dir.y), corners)?;
                motion(low, high, None, false)
            }
            GeoValue::Ray { origin, dir } => {
                let (low, high) = span(origin, (dir.x, dir.y), corners)?;
                motion(low.max(0.0), high.max(1.0), None, false)
            }
            GeoValue::Conic(c) => match c.shape {
                crate::ConicShape::Parabola { p, .. } => {
                    let reach = (8.0 * p.abs()).max(4.0);
                    motion(-reach, reach, None, false)
                }
                _ => motion(0.0, TAU, Some(TAU), true),
            },
            _ => None,
        }
    }

    /// Sett det animerte objektet til verdien `t` fra [`Self::motion`].
    pub fn set_motion(&mut self, id: ObjectId, t: f64) -> Result<(), GeoError> {
        if !t.is_finite() {
            return Err(GeoError::InvalidDefinition(msg!("geo.finite")));
        }
        let object = self.get(id).ok_or(GeoError::UnknownObject(id))?;
        let definition = match &object.definition {
            Definition::PointOnObject { object, .. } => {
                Definition::PointOnObject { object: *object, param: t }
            }
            Definition::PointAtDistance { from, length, .. } => {
                Definition::PointAtDistance { from: *from, length: length.clone(), angle: t }
            }
            Definition::Inline(def) if def.is_point_on_object() => {
                Definition::Inline(def.with_parameter(literal(t)?))
            }
            // Bare frie tall slipper gjennom der.
            Definition::Expression(_) => return self.set_number(id, t),
            _ => return Err(GeoError::NotDraggable),
        };
        self.edit(|state| {
            state.get_mut(id)?.definition = definition;
            state.recompute(&[id]);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn construction(lines: &[&str]) -> Construction {
        let mut c = Construction::new();
        for line in lines {
            let expr = c.parse(line).unwrap();
            c.input(expr).unwrap();
        }
        c
    }

    #[test]
    fn sliders_points_and_loci_move_and_can_be_rolled_back() {
        let mut c = construction(&[
            "a = 1",
            "O = (0, 0)",
            "A = (2, 0)",
            "k = Sirkel(O, A)",
            "P = PunktPå(k, 0)",
            "M = Midtpunkt(P, A)",
            "s = GeometriskSted(M, P)",
        ]);
        let corners = [Point2::new(-5.0, -5.0), Point2::new(5.0, 5.0)];
        let id = |c: &Construction, n: &str| c.find(n).unwrap();
        let slider = c.motion(id(&c, "a"), &corners).unwrap();
        assert_eq!((slider.from, slider.to), (-5.0, 5.0));
        let locus = c.motion(id(&c, "s"), &corners).unwrap();
        assert_eq!(locus.driver, id(&c, "P"));
        assert_eq!(locus.period, Some(TAU));
        assert!(c.motion(id(&c, "A"), &corners).is_none());
        let revision = c.revision();
        c.begin_group();
        c.set_motion(locus.driver, TAU / 2.0).unwrap();
        let moved = c.value(id(&c, "M")).unwrap().as_point().unwrap();
        assert!(moved.x.abs() < 1e-9);
        c.cancel_group();
        assert_eq!(c.revision(), revision);
        assert_eq!(c.value(id(&c, "M")).unwrap().as_point(), Some(Point2::new(2.0, 0.0)));
        c.set_motion(id(&c, "a"), 2.5).unwrap();
        assert!(c.set_motion(id(&c, "A"), 1.0).is_err());
    }
}
