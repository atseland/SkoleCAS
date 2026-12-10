//! Dokumentets del for visningen rundt konstruksjonen: spor brukeren beholder og navngitte
//! perspektiver.

use crate::errors::Reason;
use serde::{Deserialize, Serialize};
use skolecas_doc::Document;
use skolecas_expr::Message;

use crate::perspectives::{self, Perspective};
use crate::trace;
use crate::{Session, SurfaceKind};

/// Det som står i dokumentets `dynamics`.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Saved {
    #[serde(flatten)]
    traces: Option<trace::Saved>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    perspectives: Vec<Perspective>,
}

impl Session {
    pub(crate) fn write_dynamics(&self, document: &mut Document) -> Result<(), Message> {
        // Sporene hører til planet.
        let plane = self.surface_of(SurfaceKind::Plane);
        let saved = Saved {
            traces: plane.traces.saved(&plane.construction),
            perspectives: self.perspectives.clone(),
        };
        document.dynamics = if saved.traces.is_none() && saved.perspectives.is_empty() {
            None
        } else {
            Some(serde_json::to_value(saved).map_err(Reason::reason)?)
        };
        Ok(())
    }

    /// Les visningsdelen av et dokument, etter at objektene er lastet. En skadet del utelates.
    pub(crate) fn read_dynamics(&mut self, document: &Document) {
        let saved: Saved = document
            .dynamics
            .as_ref()
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        // Fra `load_document`, så 2D er valgt.
        debug_assert_eq!(self.selected_surface(), SurfaceKind::Plane);
        self.surface.traces.reset(saved.traces.unwrap_or_default(), &self.surface.construction);
        self.perspectives = perspectives::sanitize(saved.perspectives);
    }
}
