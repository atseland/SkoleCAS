//! Småtjenester til flyten i grensesnittet: sletting som sier hva som ble borte, angring av
//! akkurat det steget, flytting med piltastene, hva statistikken bør åpne med, og funksjoner uten
//! graf.

use crate::wire::{arguments, reply};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use skolecas_expr::Expr;
use skolecas_expr::Message;
use skolecas_geo::spreadsheet::{CellRange, Value as CellValue};
use skolecas_geo::{
    Construction, GeoObject, GeoValue, LimitReached, ObjectId, ObjectKind, SpaceValue,
};

use crate::sheet::parse_range;
use crate::{ErrorDto, Session, SurfaceKind};

/// Det en sletting fjernet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteReport {
    /// Objektet det ble bedt om å slette.
    pub name: String,
    /// Objektene som bygde på det og forsvant med det.
    pub dependents: Vec<String>,
    /// Innholdsnummeret etter slettingen, til [`Session::undo_at`].
    pub revision: u64,
}

/// Raden en innsetting skal stå på, og teksten den får.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Substitution {
    pub row: usize,
    pub source: String,
}

/// Verdiene en funksjon prøves med før den regnes som uten graf: tett rundt origo, hele tall og
/// langt ute til begge sider.
fn samples() -> impl Iterator<Item = f64> {
    let near = (0..=120).map(|k| f64::from(k) * 0.137);
    let whole = (1..=50).map(f64::from);
    let far = (1..=9).flat_map(|e| [10f64.powi(e), 10f64.powi(e) * 1.37]);
    near.chain(whole).chain(far).flat_map(|x| [x, -x])
}

/// Hvorfor en funksjon av én variabel ikke får noen graf.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoGraph {
    /// Ingen av prøveverdiene ga et endelig tall.
    NoValues,
    /// Utregningen nådde taket for dybde eller antall kall, så grafen tegnes ikke.
    TooHeavy,
}

/// Har funksjonen av én variabel ingen graf, og i så fall hvorfor? Prøvingen stopper ved første
/// endelige verdi (grafen finnes) eller første gang taket for dybde eller kall nås (for tung).
pub(crate) fn no_graph(c: &Construction, object: &GeoObject) -> Option<NoGraph> {
    if object.kind != ObjectKind::Function || c.is_pending(object.id) {
        return None;
    }
    let one = matches!(
        c.definition_expr(object.id),
        Ok(Expr::Assign { params: Some(params), .. }) if params.len() == 1
    );
    if !one {
        return None;
    }
    for x in samples() {
        match c.eval_function_checked(object.id, &[x]) {
            Err(LimitReached) => return Some(NoGraph::TooHeavy),
            Ok(Some(y)) if y.is_finite() => return None,
            Ok(_) => {}
        }
    }
    Some(NoGraph::NoValues)
}

impl Session {
    /// Slett objektet og alt som avhenger av det, og si hva det var. `None` når det ikke finnes.
    pub fn delete_reporting(&mut self, id: u64) -> Option<DeleteReport> {
        let c = self.construction();
        let own = ObjectId(id);
        let name = c.get(own)?.name.clone();
        let dependents = c
            .deletion_set(&[own])
            .into_iter()
            .filter(|other| *other != own)
            .filter_map(|other| c.get(other))
            .filter(|o| !o.auxiliary)
            .map(|o| o.name.clone())
            .collect();
        self.delete_object(id).then(|| DeleteReport { name, dependents, revision: self.step() })
    }

    /// Nummeret på innholdet slik grensesnittet får det. Det skiller de samme tilstandene som
    /// [`Session::revision`], men holder seg innenfor tallene JavaScript gjengir nøyaktig. Flaten
    /// er med (bit 32), så et nummer fra den ene flaten aldri passer med den andre.
    pub(crate) fn step(&self) -> u64 {
        let surface = u64::from(self.selected_surface() == SurfaceKind::Space);
        (self.frame_revision << 33) + (surface << 32) + self.construction().revision()
    }

    /// Angre, men bare hvis innholdet fortsatt er det med nummeret `revision`.
    pub fn undo_at(&mut self, revision: u64) -> bool {
        self.step() == revision && self.undo()
    }

    /// Flytt et punkt `delta` fra der det er nå. Piltastene kan komme tettere enn visningen
    /// hentes, så utgangspunktet leses her.
    pub fn nudge_point(&mut self, id: u64, [dx, dy, dz]: [f64; 3], units_per_px: f64) -> bool {
        let c = self.construction();
        let Some(object) = c.get(ObjectId(id)) else { return false };
        if c.is_free_point3(ObjectId(id)) {
            let GeoValue::Space(SpaceValue::Point(p)) = &object.value else { return false };
            let to = [p.x + dx, p.y + dy, p.z + dz];
            return self.move_point3(id, to, units_per_px, None);
        }
        let Some(p) = object.value.as_point() else { return false };
        self.move_point(id, p.x + dx, p.y + dy, units_per_px, None)
    }

    /// «Sett inn» på CAS-rad `row` (fra 1), der `text` er det som står i feltet. En tom rad virker
    /// på svaret over, og en definisjon beholdes: innsettingen skrives da på en ny rad nederst som
    /// viser til den. `None` når det ikke er noe å sette inn i. Endrer ingenting.
    pub fn cas_substitution(
        &self,
        row: usize,
        text: &str,
        variable: &str,
        value: &str,
    ) -> Option<Substitution> {
        let text = text.trim();
        let (row, target) = if text.is_empty() {
            (row, format!("${}", row.checked_sub(1).filter(|above| *above > 0)?))
        } else if text.contains(":=") {
            let below = crate::document::rows(self.construction()).len() + 1;
            (below, format!("${row}"))
        } else {
            (row, text.to_owned())
        };
        Some(Substitution { row, source: format!("Substituer({target}; {variable} = {value})") })
    }

    /// Kolonnene i området som har tall, så statistikken kan velge noe som gir mening.
    pub fn stats_columns(&self, range: &str) -> Result<Vec<u16>, ErrorDto> {
        let range: CellRange = parse_range(range)?;
        let sheet = self.construction().sheet();
        let mut found: Vec<u16> = sheet
            .cells()
            .filter(|c| range.contains(*c) && matches!(sheet.value(*c), CellValue::Number(_)))
            .map(skolecas_geo::spreadsheet::CellRef::col)
            .collect();
        found.sort_unstable();
        found.dedup();
        Ok(found)
    }
}

#[derive(Deserialize)]
struct Id {
    id: u64,
}

#[derive(Deserialize)]
struct At {
    revision: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Nudge {
    id: u64,
    delta: [f64; 3],
    units_per_px: f64,
}

#[derive(Deserialize)]
struct Range {
    range: String,
}

#[derive(Deserialize)]
struct Substitute {
    row: usize,
    text: String,
    variable: String,
    value: String,
}

pub(crate) fn handles(command: &str) -> bool {
    matches!(
        command,
        "delete_reporting" | "undo_at" | "nudge_point" | "stats_columns" | "cas_substitution"
    )
}

pub(crate) fn rpc(s: &mut Session, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "delete_reporting" => reply(s.delete_reporting(arguments::<Id>(args)?.id)),
        "undo_at" => Ok(json!(s.undo_at(arguments::<At>(args)?.revision))),
        "nudge_point" => {
            let a: Nudge = arguments(args)?;
            Ok(json!(s.nudge_point(a.id, a.delta, a.units_per_px)))
        }
        "cas_substitution" => {
            let a: Substitute = arguments(args)?;
            reply(s.cas_substitution(a.row, &a.text, &a.variable, &a.value))
        }
        _ => reply(s.stats_columns(&arguments::<Range>(args)?.range)?),
    }
}
