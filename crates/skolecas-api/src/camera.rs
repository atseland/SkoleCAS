//! 3D-kameraet slik det lagres i `.skcas`.
//!
//! Grensesnittet går i bane rundt midten av en boks med halv sidekant `half`. Filen har kameraet
//! som mål og avstand: målet er midten av boksen, og avstanden er `6,6 · half`, som er avstanden
//! kameraet står i når panelet er minst like bredt som høyt (se `ui/src/space/camera.ts`).

use serde::{Deserialize, Serialize};
use skolecas_doc::{Camera, Document};

/// Avstanden i filen per halve sidekant.
const DISTANCE_PER_HALF: f64 = 6.6;
/// Grensene grensesnittet holder boksen innenfor.
const HALF: (f64, f64) = (1e-4, 1e6);

/// Kameraet slik 3D-visningen holder det. Vinkler i radianer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OrbitState {
    pub azimuth: f64,
    pub elevation: f64,
    pub half: f64,
    pub center: [f64; 3],
}

/// Kameraet i dokumentet, når det har ett.
pub(crate) fn saved(document: &Document) -> Option<OrbitState> {
    let view = &document.views.view3d;
    let Camera { azimuth, elevation, distance, target } = view.camera;
    let state =
        OrbitState { azimuth, elevation, half: distance / DISTANCE_PER_HALF, center: target };
    view.camera_saved.then_some(state).and_then(cleaned)
}

/// Husk kameraet. Ugyldige verdier forkastes.
pub(crate) fn store(document: &mut Document, state: OrbitState) {
    let Some(state) = cleaned(state) else { return };
    let view = &mut document.views.view3d;
    view.camera = Camera {
        azimuth: state.azimuth,
        elevation: state.elevation,
        distance: state.half * DISTANCE_PER_HALF,
        target: state.center,
    };
    view.camera_saved = true;
}

fn cleaned(state: OrbitState) -> Option<OrbitState> {
    let finite = [state.azimuth, state.elevation, state.half]
        .iter()
        .chain(&state.center)
        .all(|v| v.is_finite());
    (finite && state.half > 0.0).then(|| OrbitState {
        elevation: state.elevation.clamp(-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2),
        half: state.half.clamp(HALF.0, HALF.1),
        ..state
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Session, ViewUpdate};

    const SEEN: OrbitState =
        OrbitState { azimuth: 1.25, elevation: -0.4, half: 12.5, center: [1.0, -2.0, 3.0] };

    fn update(s: &Session, camera: OrbitState) -> ViewUpdate {
        ViewUpdate {
            generation: s.view_state().generation,
            camera: Some(camera),
            ..ViewUpdate::default()
        }
    }

    #[test]
    fn the_camera_is_saved_with_the_document() {
        let mut s = Session::new();
        assert_eq!(s.view_state().camera, None);
        let dirty = s.document_state().dirty;
        assert!(s.set_view_state(update(&s, SEEN)).accepted);
        assert_eq!(s.document_state().dirty, dirty, "å snu på visningen er ingen endring");
        let bytes = skolecas_doc::to_bytes(&s.to_document().unwrap()).unwrap();
        let mut copy = Session::new();
        copy.load_document(&skolecas_doc::from_bytes(&bytes).unwrap()).unwrap();
        let found = copy.view_state().camera.unwrap();
        assert!((found.half - SEEN.half).abs() < 1e-12);
        assert_eq!(
            (found.azimuth, found.elevation, found.center),
            (SEEN.azimuth, SEEN.elevation, SEEN.center)
        );
        copy.new_document();
        assert_eq!(copy.view_state().camera, None);
    }

    #[test]
    fn invalid_cameras_and_old_documents_are_ignored() {
        let mut s = Session::new();
        for bad in [OrbitState { half: -1.0, ..SEEN }, OrbitState { azimuth: f64::NAN, ..SEEN }] {
            s.set_view_state(update(&s, bad));
            assert_eq!(s.view_state().camera, None);
        }
        // En fil uten merket har bare standardverdiene i formatet.
        let mut document = s.to_document().unwrap();
        document.views.view3d.camera.azimuth = 2.0;
        s.load_document(&document).unwrap();
        assert_eq!(s.view_state().camera, None);
    }
}
