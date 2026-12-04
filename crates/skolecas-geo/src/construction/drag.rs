//! Draing: hva som kan flyttes, og hvilke frie punkter som må med.

use std::collections::BTreeSet;

use skolecas_expr::{eval_f64, msg};

use super::{Construction, State};
use crate::compute;
use crate::expression::GeoEnv;
use crate::{Definition, GeoError, ObjectId, ObjectKind, Point2, modes};

impl Construction {
    /// Kan objektet flyttes, enten som punkt eller ved å flytte punktene det hviler på?
    pub fn is_movable(&self, id: ObjectId) -> bool {
        let Some(object) = self.get(id) else { return false };
        if object.kind == ObjectKind::Point {
            return object.is_draggable_point();
        }
        if object.kind == ObjectKind::Text {
            return modes::movable_text(object);
        }
        if object.style.look.fixed {
            return false;
        }
        let mut movers = BTreeSet::new();
        collect_movers(&self.state, id, &mut movers) && !movers.is_empty()
    }

    /// Dra et fritt punkt, et punkt på et objekt (projiseres på bæreren) eller endepunktet til et
    /// linjestykke med fast lengde (dreies). Legg hele bevegelsen i en gruppe for ett angresteg.
    pub fn drag_point(&mut self, id: ObjectId, x: f64, y: f64) -> Result<(), GeoError> {
        let target = Point2::new(x, y);
        if !target.is_finite() {
            return Err(GeoError::InvalidDefinition(msg!("geo.finite")));
        }
        if self.state.get(id)?.style.look.fixed {
            return Err(GeoError::NotDraggable);
        }
        self.edit(|state| {
            move_point(state, id, target)?;
            state.recompute(&[id]);
            Ok(())
        })
    }

    /// Forskyv et helt objekt ved å flytte de frie punktene det er bygget på. Virker bare når alle
    /// punktene objektet hviler på er frie; ellers [`GeoError::NotDraggable`].
    pub fn drag_object(&mut self, id: ObjectId, dx: f64, dy: f64) -> Result<(), GeoError> {
        let delta = Point2::new(dx, dy);
        if !delta.is_finite() {
            return Err(GeoError::InvalidDefinition(msg!("geo.finite")));
        }
        let object = self.state.get(id)?;
        if object.kind == ObjectKind::Point {
            let Some(p) = object.value.as_point().filter(|_| object.is_draggable_point()) else {
                return Err(GeoError::NotDraggable);
            };
            return self.drag_point(id, p.x + dx, p.y + dy);
        }
        if object.kind == ObjectKind::Text {
            return self.edit(|state| modes::move_text(state, id, dx, dy));
        }
        if object.style.look.fixed {
            return Err(GeoError::NotDraggable);
        }
        let mut movers = BTreeSet::new();
        if !collect_movers(&self.state, id, &mut movers) || movers.is_empty() {
            return Err(GeoError::NotDraggable);
        }
        self.edit(|state| {
            let movers: Vec<ObjectId> = movers.into_iter().collect();
            for m in &movers {
                if let Definition::FreePoint { x, y } = &mut state.get_mut(*m)?.definition {
                    *x += dx;
                    *y += dy;
                }
            }
            state.recompute(&movers);
            Ok(())
        })
    }
}

/// Samle de frie punktene som må flyttes for å forskyve `id`. `false` hvis noe holder objektet fast.
fn collect_movers(state: &State, id: ObjectId, movers: &mut BTreeSet<ObjectId>) -> bool {
    let Ok(object) = state.get(id) else { return false };
    if matches!(object.definition, Definition::Expression(_) | Definition::Inline(_)) {
        return false;
    }
    object.definition.object_parents().iter().all(|p| match state.get(*p) {
        Ok(parent) if parent.kind == ObjectKind::Point => collect_point(state, *p, movers),
        Ok(_) => collect_movers(state, *p, movers),
        Err(_) => false,
    })
}

fn collect_point(state: &State, id: ObjectId, movers: &mut BTreeSet<ObjectId>) -> bool {
    if state.get(id).is_ok_and(|o| o.style.look.fixed) {
        return false;
    }
    match state.get(id).map(|o| &o.definition) {
        Ok(Definition::FreePoint { .. }) => {
            movers.insert(id);
            true
        }
        // Endepunktet med fast avstand følger med startpunktet.
        Ok(Definition::PointAtDistance { from, .. }) => collect_point(state, *from, movers),
        _ => false,
    }
}

fn move_point(state: &mut State, id: ObjectId, target: Point2) -> Result<(), GeoError> {
    if let Definition::Inline(def) = &state.get(id)?.definition {
        let moved = crate::inline::dragged(state, def, target).ok_or(GeoError::NotDraggable)?;
        state.get_mut(id)?.definition = Definition::Inline(moved);
        return Ok(());
    }
    let new_param = match &state.get(id)?.definition {
        Definition::FreePoint { .. } => None,
        Definition::PointOnObject { object, .. } => {
            compute::project(&state.get(*object)?.value, target)
        }
        Definition::PointAtDistance { from, angle, .. } => {
            let object = state.get(id)?;
            let anchor = state.get(*from)?.value.as_point();
            let length =
                object.definition.expr().and_then(|e| eval_f64(e, &GeoEnv::new(state)).ok());
            Some(match (anchor, length) {
                (Some(a), Some(len)) if !a.coincides(target) => {
                    let towards = if len < 0.0 { a - target } else { target - a };
                    towards.angle()
                }
                _ => *angle,
            })
        }
        _ => return Err(GeoError::NotDraggable),
    };
    match &mut state.get_mut(id)?.definition {
        Definition::FreePoint { x, y } => (*x, *y) = (target.x, target.y),
        Definition::PointOnObject { param, .. } => *param = new_param.unwrap_or(*param),
        Definition::PointAtDistance { angle, .. } => *angle = new_param.unwrap_or(*angle),
        _ => {}
    }
    Ok(())
}
