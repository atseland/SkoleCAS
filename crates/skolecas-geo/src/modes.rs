//! Dokumentvalg som påvirker konstruksjonen (vinkelenhet, etiketter) og det objekter kan vise i
//! grafikkfeltet: synlighetsvilkår, plasserte tekster og glidere.

use skolecas_expr::msg;
use skolecas_expr::{Expr, eval_f64};

use crate::construction::{GeoObject, State, free_number, literal, literal_value};
use crate::expression::{self, GeoEnv};
use crate::graph;
use crate::{Construction, GeoError, GeoValue, Labeling, ObjectId, ObjectKind, Point2};

/// En tekst med plass i koordinatsystemet.
#[derive(Debug, Clone, PartialEq)]
pub struct TextPlacement {
    pub text: String,
    pub position: Point2,
    /// Teksten er LaTeX.
    pub latex: bool,
}

/// Er objektet synlig og vilkåret oppfylt?
pub(crate) fn shown(state: &State, object: &GeoObject) -> bool {
    if !object.style.visible {
        return false;
    }
    let Some(condition) = &object.style.look.condition else { return true };
    match eval_f64(condition, &GeoEnv::new(state)) {
        Ok(v) => v != 0.0 && !v.is_nan(),
        // Et vilkår som ikke lenger lar seg regne ut, skjuler ingenting.
        Err(_) => true,
    }
}

/// Tallparet i `Tekst("…", (1, 2))`.
fn literal_anchor(object: &GeoObject) -> Option<(f64, f64)> {
    let parts = expression::text_parts(object.definition.expr()?)?;
    let Expr::Tuple(items) = parts.at else { return None };
    let [x, y] = items.as_slice() else { return None };
    Some((literal_value(x)?, literal_value(y)?))
}

pub(crate) fn movable_text(object: &GeoObject) -> bool {
    object.kind == ObjectKind::Text && !object.style.look.fixed && literal_anchor(object).is_some()
}

/// Flytt en tekst som står på et skrevet tallpar.
pub(crate) fn move_text(state: &mut State, id: ObjectId, dx: f64, dy: f64) -> Result<(), GeoError> {
    let object = state.get(id)?;
    if !movable_text(object) {
        return Err(GeoError::NotDraggable);
    }
    let (x, y) = literal_anchor(object).ok_or(GeoError::NotDraggable)?;
    let round = |v: f64| (v * 1e6).round() / 1e6;
    let at = Expr::Tuple(vec![literal(round(x + dx))?, literal(round(y + dy))?]);
    if let Some(expr) = state.get_mut(id)?.definition.expr_mut() {
        let call = match expr {
            Expr::Assign { pieces, .. } if pieces.len() == 1 => &mut pieces[0].value,
            other => other,
        };
        if let Expr::Call { args, .. } = call
            && let Some(slot) = args.get_mut(1)
        {
            *slot = at;
        }
    }
    state.refresh(id);
    Ok(())
}

impl Construction {
    /// Regnes vinkler i grader?
    pub fn degrees(&self) -> bool {
        self.degrees
    }

    /// Bytt vinkelenhet. Alt regnes ut på nytt; valget hører til dokumentet og angres ikke.
    pub fn set_degrees(&mut self, degrees: bool) {
        self.degrees = degrees;
        self.sync_mode();
    }

    /// Gi tilstanden gjeldende vinkelenhet, f.eks. etter angring.
    pub(crate) fn sync_mode(&mut self) {
        if self.state.degrees != self.degrees {
            self.state.degrees = self.degrees;
            for id in self.state.topological_order() {
                self.state.refresh(id);
            }
            if self.state.has_cells() {
                crate::sheet::recalculate(&mut self.state);
            }
        }
        self.sync_view();
    }

    /// Utsnittet (`x` fra og til) punkter på grafer uten definisjonsmengde er søkt i.
    pub fn search_view(&self) -> Option<(f64, f64)> {
        self.view
    }

    /// Sett utsnittet av grafen som er synlig. Nullpunkter, topp- og bunnpunkter og skjæringer
    /// på en graf som ikke har noen definisjonsmengde og ikke lar seg løse for hele tallinja, letes
    /// da i utsnittet, og de regnes ut på nytt. Utsnittet hører ikke til dokumentet: det angres
    /// ikke og gjør ikke dokumentet ulagret. `true` når noe objekt viser noe annet etterpå.
    pub fn set_search_view(&mut self, view: Option<(f64, f64)>) -> bool {
        self.view = view.filter(|(a, b)| a.is_finite() && b.is_finite() && a < b);
        self.sync_view()
    }

    /// Gi tilstanden gjeldende utsnitt og regn ut det som avhenger av det.
    pub(crate) fn sync_view(&mut self) -> bool {
        if self.state.view == self.view {
            return false;
        }
        let ids: Vec<ObjectId> = self
            .state
            .objects
            .values()
            .filter(|o| graph::uses_view(&o.definition))
            .map(|o| o.id)
            .collect();
        let before: Vec<_> = ids
            .iter()
            .map(|id| (self.state.objects.get(id).cloned(), self.search_limit(*id)))
            .collect();
        self.state.view = self.view;
        if ids.is_empty() {
            return false;
        }
        self.state.recompute(&ids);
        ids.iter().zip(before).any(|(id, (object, limit))| {
            let same = match (&object, self.state.objects.get(id)) {
                (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b) || a == b,
                _ => false,
            };
            !same || limit != self.search_limit(*id)
        })
    }

    /// Hvilke objekter som får etikett når de lages. Eksisterende objekter endres ikke.
    pub fn set_labeling(&mut self, labeling: Labeling) {
        self.labeling = labeling;
    }

    /// Er objektet synlig og synlighetsvilkåret oppfylt?
    pub fn is_shown(&self, id: ObjectId) -> bool {
        self.state.objects.get(&id).is_some_and(|o| shown(&self.state, o))
    }

    /// Sett eller fjern synlighetsvilkåret.
    pub fn set_condition(&mut self, id: ObjectId, condition: Option<Expr>) -> Result<(), GeoError> {
        if let Some(expr) = &condition {
            expression::check_numeric(&self.state, expr)?;
        }
        self.edit(|state| {
            state.get_mut(id)?.style.look.condition = condition;
            Ok(())
        })
    }

    /// Teksten og plassen til et tekstobjekt som skal tegnes.
    pub fn text_placement(&self, id: ObjectId) -> Option<TextPlacement> {
        let object = self.state.objects.get(&id)?;
        let GeoValue::Text(text) = &object.value else { return None };
        let parts = expression::text_parts(object.definition.expr()?)?;
        let env = GeoEnv::new(&self.state);
        let position = match parts.at {
            Expr::Tuple(items) => match items.as_slice() {
                [x, y] => Point2::new(eval_f64(x, &env).ok()?, eval_f64(y, &env).ok()?),
                _ => return None,
            },
            Expr::Symbol(name) => self.state.by_name(name).ok()?.value.as_point()?,
            _ => return None,
        };
        position.is_finite().then(|| TextPlacement {
            text: text.clone(),
            position,
            latex: parts.latex,
        })
    }

    /// Vis glideren til et fritt tall i grafikkfeltet på `position`, eller skjul den der.
    pub fn set_slider_position(
        &mut self,
        id: ObjectId,
        position: Option<Point2>,
    ) -> Result<(), GeoError> {
        if position.is_some_and(|p| !p.is_finite()) {
            return Err(GeoError::InvalidDefinition(msg!("geo.finite")));
        }
        self.edit(|state| {
            free_number(state, id)?;
            let object = state.get_mut(id)?;
            let spec = object.slider.as_mut().ok_or(GeoError::NotFreeNumber)?;
            spec.position = position;
            Ok(())
        })
    }

    /// Kan objektet vises som en glider i grafikkfeltet?
    pub fn slider_position(&self, id: ObjectId) -> Option<Point2> {
        self.state.objects.get(&id)?.slider?.position
    }
}
