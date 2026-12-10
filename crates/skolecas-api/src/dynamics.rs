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
    /// Sporene i 3D (planets ligger flatt ovenfor, slik filene alltid har hatt dem).
    #[serde(skip_serializing_if = "Option::is_none")]
    space_traces: Option<trace::Saved>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    perspectives: Vec<Perspective>,
}

impl Session {
    pub(crate) fn write_dynamics(&self, document: &mut Document) -> Result<(), Message> {
        let saved_on = |kind| {
            let surface = self.surface_of(kind);
            surface.traces.saved(&surface.construction)
        };
        let saved = Saved {
            traces: saved_on(SurfaceKind::Plane),
            space_traces: saved_on(SurfaceKind::Space),
            perspectives: self.perspectives.clone(),
        };
        document.dynamics = if saved.traces.is_none()
            && saved.space_traces.is_none()
            && saved.perspectives.is_empty()
        {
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
        for (kind, traces) in
            [(SurfaceKind::Plane, saved.traces), (SurfaceKind::Space, saved.space_traces)]
        {
            let surface = self.surface_mut_of(kind);
            surface.traces.reset(traces.unwrap_or_default(), &surface.construction);
        }
        self.perspectives = perspectives::sanitize(saved.perspectives);
    }
}
