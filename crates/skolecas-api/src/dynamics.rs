//! Dokumentets del for visningen rundt konstruksjonen: spor brukeren beholder og navngitte
//! perspektiver.

use serde::{Deserialize, Serialize};
use skolecas_doc::Document;

use crate::Session;
use crate::trace;

/// Det som står i dokumentets `dynamics`.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Saved {
    #[serde(flatten)]
    traces: Option<trace::Saved>,
}

impl Session {
    pub(crate) fn write_dynamics(&self, document: &mut Document) -> Result<(), String> {
        let saved = Saved { traces: self.traces.saved(&self.construction) };
        document.dynamics = match saved.traces {
            None => None,
            Some(_) => Some(serde_json::to_value(saved).map_err(|e| e.to_string())?),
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
        self.traces.reset(saved.traces.unwrap_or_default(), &self.construction);
    }
}
