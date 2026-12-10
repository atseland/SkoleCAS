//! Gliderne i bevegelse: dratt i grafikkfeltet og animert. Takten på bildene er grensesnittets;
//! farten, vendingen og verdiene er motorens.

use serde::{Deserialize, Serialize};
use skolecas_geo::ObjectId;

use super::Session;
use crate::contract::SLIDER_PX;

/// Sekunder fra den ene enden av glideren til den andre.
const SWEEP_SECONDS: f64 = 5.0;

/// Hvor en animasjon er: verdien før den rundes til steget, og retningen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SweepPhase {
    pub value: f64,
    pub falling: bool,
}

impl SweepPhase {
    /// Fasen `seconds` senere på en glider fra `min` til `max`. Når den en ende, stopper den der
    /// og snur.
    fn after(mut self, seconds: f64, min: f64, max: f64) -> Self {
        let direction = if self.falling { -1.0 } else { 1.0 };
        self.value += direction * seconds * (max - min) / SWEEP_SECONDS;
        if self.value >= max {
            self = SweepPhase { value: max, falling: true };
        }
        if self.value <= min {
            self = SweepPhase { value: min, falling: false };
        }
        self
    }
}

impl Session {
    /// Verdien og grensene til glideren `id`.
    fn slider_state(&self, id: u64) -> Option<(f64, f64, f64)> {
        let object = self.surface.construction.get(ObjectId(id))?;
        let spec = object.slider?;
        Some((object.value.as_number()?, spec.min, spec.max))
    }

    /// Dra knotten til `offset_px` skjermpiksler fra venstre ende av sporet.
    pub fn drag_slider(&mut self, id: u64, offset_px: f64, gesture: u64) -> bool {
        let Some((_, min, max)) = self.slider_state(id).filter(|_| offset_px.is_finite()) else {
            return false;
        };
        let share = (offset_px / SLIDER_PX).clamp(0.0, 1.0);
        self.set_slider(id, min + share * (max - min), Some(gesture))
    }

    /// Animer glideren videre. `frames` er sekundene hvert bilde siden forrige kall varte, og
    /// `from` svaret på det kallet; `None` starter oppover fra der glideren står. `None` tilbake
    /// når objektet ikke er en glider.
    pub fn sweep_slider(
        &mut self,
        id: u64,
        from: Option<SweepPhase>,
        frames: &[f64],
        gesture: u64,
    ) -> Option<SweepPhase> {
        let (value, min, max) = self.slider_state(id)?;
        let start = from
            .filter(|phase| phase.value.is_finite())
            .unwrap_or(SweepPhase { value, falling: false });
        let phase = frames
            .iter()
            .filter(|s| s.is_finite())
            .fold(start, |phase, s| phase.after(s.clamp(0.0, SWEEP_SECONDS), min, max));
        self.set_slider(id, phase.value, Some(gesture));
        Some(phase)
    }
}
