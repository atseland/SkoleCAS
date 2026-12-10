//! Hvert objekt har en rad i CAS-loggen. Dette er det ene stedet regelen håndheves: en handling
//! som kan lage objekter, går gjennom [`Session::with_rows`], og det den lager som ingen rad eier,
//! får en figurrad i samme angresteg.

use std::collections::{BTreeMap, BTreeSet};

use skolecas_expr::Expr;
use skolecas_geo::ObjectId;

use super::Session;
use crate::{cas_rows, document};

/// Kommandoene utenfor CAS som lager objekter: Python, regnearket, tabellen, statistikken,
/// dupliser og forslagene (nullpunkter, topp/bunn, skjæringer). Klikkverktøyene i CAS og CAS-
/// radene selv går gjennom samme steg fra `session/`.
pub(crate) const MAKES_OBJECTS: [&str; 6] = [
    "duplicate_object",
    "apply_suggestion",
    "python_to_graphics",
    "sheet_make_list",
    "stats_to_graphics",
    "table_manual_set",
];

/// Det som fantes før handlingen.
pub(crate) struct Before {
    ids: BTreeSet<ObjectId>,
    /// Definisjonen til hvert objekt en rad viser, og radens tekst.
    definitions: BTreeMap<ObjectId, (Expr, String)>,
}

impl Session {
    /// Start en handling som kan lage objekter: ett angresteg, og nye objekter får ikke navn som
    /// en CAS-rad alt gir en verdi.
    pub(crate) fn begin_rows(&mut self) -> Before {
        self.end_gesture();
        self.surface.construction.begin_group();
        let rows = document::rows(&self.surface.construction);
        self.surface.construction.reserve_names(cas_rows::defined_names(&rows));
        Before {
            ids: self.surface.construction.objects().map(|o| o.id).collect(),
            definitions: cas_rows::shown_definitions(&self.surface.construction, &rows),
        }
    }

    /// Avslutt handlingen: nye objekter ingen rad eier, får en rad, og rader som viser et objekt
    /// som har fått ny definisjon, skrives om.
    pub(crate) fn end_rows(&mut self, before: Before) {
        self.surface.construction.reserve_names(Default::default());
        let made: Vec<ObjectId> = self
            .surface
            .construction
            .objects()
            .map(|o| o.id)
            .filter(|id| !before.ids.contains(id))
            .collect();
        let rows = document::rows(&self.surface.construction);
        // Endrer bare radene, så det kan ikke feile på objektene.
        let _ = self.change_rows(rows, |c, rows| {
            cas_rows::follow_definitions(c, rows, &before.definitions);
            cas_rows::give_rows(c, rows, &made);
            Ok(())
        });
        self.surface.construction.end_group();
    }

    /// Gjør `act` slik at automatiske navn hopper over navn CAS-radene definerer, uten at det den
    /// lager får rader. Er navnene alt reservert (inne i `with_rows`), gjør den ingenting ekstra.
    pub(crate) fn avoiding_row_names<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        let own = self.surface.construction.reserved_names_is_empty();
        if own {
            let rows = document::rows(&self.surface.construction);
            self.surface.construction.reserve_names(cas_rows::defined_names(&rows));
        }
        let out = act(self);
        if own {
            self.surface.construction.reserve_names(Default::default());
        }
        out
    }

    /// Gjør `act` som én handling der alt den lager, får en rad.
    pub(crate) fn with_rows<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.begin_rows();
        let out = act(self);
        self.end_rows(before);
        out
    }
}
