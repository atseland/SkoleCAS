//! Alt grensesnittet viser av innholdet etter en endring, i ett svar.
//!
//! Objektene og CAS-radene sendes som endringer (K1 i docs/ytelse.md). Spørreren oppgir merket på
//! listene den har (`Known`), og svaret har bare det som er nytt, endret eller borte siden. Et
//! merke er et løpenummer som aldri gis to ganger, heller ikke etter en omstart av motoren, og
//! motoren husker listene den sendte med det siste ([`Sent`]). Hele lista sendes når merket ikke
//! er det siste motoren ga, og når dokumentet, oppgaven, flaten eller innholdet på flaten er
//! byttet ut, eller noe er angret eller gjort om siden ([`Scope`]). Et objekt eller en rad er
//! endret når JSON-en er en annen enn den som ble sendt, byte for byte.
//!
//! Slik flettes endringene inn (likt i [`apply_objects`], [`apply_rows`] og
//! `ui/src/listChanges.ts`):
//! - Objektene: ta bort id-ene i `removed`, bytt ut objektene i `changed` som fantes der de står,
//!   og legg de nye sist, i rekkefølgen de har i `changed`. Står `order` der, er det alle id-ene i
//!   riktig rekkefølge; den sendes bare når reglene over gir en annen.
//! - Radene: kort av eller forleng lista til `len`, og sett hver rad i `changed` på plassen
//!   `index`. Radene har ingen id; plassen er radnummeret.
//!
//! Deloppgavene (K2) og verktøyene sendes bare når de er andre enn dem med merket spørreren oppgir.

use crate::wire::{arguments, reply};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_expr::Message;

use crate::errors::Reason;

use crate::{
    CasRowDto, DocumentState, ErrorDto, Host, ObjectDto, Subtasks, SurfaceKind, TaskList,
    ToolShelves,
};

/// Merkene på listene spørreren har fra før; tom tekst betyr ingen.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Known {
    pub objects: String,
    pub cas_rows: String,
    pub subtasks: String,
    pub tools: String,
}

/// Objektene: hele lista, eller det som er endret siden merket spørreren oppga.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ObjectList {
    /// Hele lista, i rekkefølge.
    All { items: Vec<ObjectDto> },
    /// Endringene; se modulen for hvordan de flettes inn.
    Changes {
        /// Objektene som er nye eller endret, i rekkefølgen de står i lista.
        changed: Vec<ObjectDto>,
        /// Id-ene til objektene som er borte.
        removed: Vec<u64>,
        /// Alle id-ene i rekkefølge, når den ikke følger av forrige liste.
        order: Option<Vec<u64>>,
    },
}

/// CAS-radene: hele lista, eller det som er endret siden merket spørreren oppga.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RowList {
    /// Hele lista, i rekkefølge.
    All { items: Vec<CasRowDto> },
    /// Endringene; se modulen for hvordan de flettes inn.
    Changes {
        /// Antall rader.
        len: usize,
        /// Radene som er nye eller endret, med plassen de står på (fra 0).
        changed: Vec<RowAt>,
    },
}

/// En rad og plassen den står på i lista, fra 0.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RowAt {
    pub index: usize,
    pub row: CasRowDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub objects: ObjectList,
    pub objects_stamp: String,
    pub document: DocumentState,
    /// Oppgavene i dokumentet, til fanene.
    pub tasks: TaskList,
    pub cas_rows: RowList,
    pub cas_stamp: String,
    /// Deloppgavene i den valgte oppgaven og neste ledige merke (P3), eller ingenting når
    /// spørreren har dem.
    pub subtasks: Option<Subtasks>,
    pub subtasks_stamp: String,
    /// Verktøyene brukeren har laget, eller ingenting når spørreren har dem.
    pub tools: Option<ToolShelves>,
    pub tools_stamp: String,
}

/// Det en liste hører til. Er det et annet enn da lista sist ble sendt, sendes hele lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scope {
    document: u64,
    task: u64,
    surface: SurfaceKind,
    /// Innholdet på flaten; nytt etter «Ny», «Åpne» og gjenoppretting.
    generation: u64,
    /// Angre og gjøre om på flaten.
    history: u64,
}

/// En liste slik den sist ble sendt: merket, hva den hørte til, og JSON-en til hvert element.
#[derive(Debug, Clone)]
struct Base<K> {
    stamp: String,
    scope: Scope,
    items: Vec<(K, Vec<u8>)>,
}

/// Objektene og radene som sist ble sendt med `ui_snapshot`.
#[derive(Debug, Clone, Default)]
pub(crate) struct Sent {
    objects: Option<Base<u64>>,
    rows: Option<Base<()>>,
}

/// Et merke ingen liste har hatt før, heller ikke før en omstart: tiden motoren startet og et
/// løpenummer.
fn new_stamp() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    static RUN: OnceLock<String> = OnceLock::new();
    let run = RUN.get_or_init(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        format!("{nanos:x}-{:x}", std::process::id())
    });
    format!("{run}.{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Forrige liste, når spørreren har den: samme merke og det samme den hørte til.
fn usable<'a, K>(base: Option<&'a Base<K>>, known: &str, scope: Scope) -> Option<&'a Base<K>> {
    base.filter(|b| !known.is_empty() && b.stamp == known && b.scope == scope)
}

/// Merket for en liste: det samme når ingenting er endret, ellers et nytt.
fn stamp_for<K>(before: Option<&Base<K>>, unchanged: bool) -> String {
    match before {
        Some(base) if unchanged => base.stamp.clone(),
        _ => new_stamp(),
    }
}

fn encode<T: Serialize>(item: &T) -> Result<Vec<u8>, Message> {
    serde_json::to_vec(item).map_err(Reason::reason)
}

/// Objektene `items` som endringer siden `base`, når spørreren har den lista.
fn objects_since(
    base: Option<&Base<u64>>,
    known: &str,
    scope: Scope,
    items: Vec<ObjectDto>,
) -> Result<(ObjectList, Base<u64>), Message> {
    let encoded =
        items.iter().map(|o| Ok((o.id, encode(o)?))).collect::<Result<Vec<_>, Message>>()?;
    let before = usable(base, known, scope);
    let list = match before {
        None => ObjectList::All { items },
        Some(base) => {
            let was: HashMap<u64, &[u8]> =
                base.items.iter().map(|(id, json)| (*id, json.as_slice())).collect();
            let now: HashSet<u64> = encoded.iter().map(|(id, _)| *id).collect();
            debug_assert_eq!(now.len(), encoded.len(), "to objekter med samme id");
            let removed: Vec<u64> =
                base.items.iter().map(|(id, _)| *id).filter(|id| !now.contains(id)).collect();
            let changed: Vec<ObjectDto> = items
                .into_iter()
                .zip(&encoded)
                .filter(|(_, (id, json))| was.get(id) != Some(&json.as_slice()))
                .map(|(o, _)| o)
                .collect();
            // Rekkefølgen reglene gir: de som står igjen, så de nye.
            let kept = base.items.iter().map(|(id, _)| *id).filter(|id| now.contains(id));
            let added = encoded.iter().map(|(id, _)| *id).filter(|id| !was.contains_key(id));
            let follows = kept.chain(added).eq(encoded.iter().map(|(id, _)| *id));
            let order = (!follows).then(|| encoded.iter().map(|(id, _)| *id).collect());
            ObjectList::Changes { changed, removed, order }
        }
    };
    let unchanged = matches!(&list, ObjectList::Changes { changed, removed, order }
        if changed.is_empty() && removed.is_empty() && order.is_none());
    let stamp = stamp_for(before, unchanged);
    Ok((list, Base { stamp, scope, items: encoded }))
}

/// Radene `items` som endringer siden `base`, når spørreren har den lista.
fn rows_since(
    base: Option<&Base<()>>,
    known: &str,
    scope: Scope,
    items: Vec<CasRowDto>,
) -> Result<(RowList, Base<()>), Message> {
    let encoded =
        items.iter().map(|r| Ok(((), encode(r)?))).collect::<Result<Vec<_>, Message>>()?;
    let before = usable(base, known, scope);
    let list = match before {
        None => RowList::All { items },
        Some(base) => {
            let len = items.len();
            let changed: Vec<RowAt> = items
                .into_iter()
                .zip(&encoded)
                .enumerate()
                .filter(|(index, (_, ((), json)))| {
                    base.items.get(*index).map(|((), j)| j) != Some(json)
                })
                .map(|(index, (row, _))| RowAt { index, row })
                .collect();
            RowList::Changes { len, changed }
        }
    };
    let unchanged = matches!((&list, before), (RowList::Changes { len, changed }, Some(base))
        if changed.is_empty() && *len == base.items.len());
    let stamp = stamp_for(before, unchanged);
    Ok((list, Base { stamp, scope, items: encoded }))
}

/// Verdien når den er en annen enn den med merket `known`, og merket den har nå.
fn unless_known<T: Serialize>(value: T, known: &str) -> Result<(Option<T>, String), Message> {
    let mut hasher = DefaultHasher::new();
    serde_json::to_string(&value).map_err(Reason::reason)?.hash(&mut hasher);
    let stamp = format!("{:016x}", hasher.finish());
    Ok(((stamp != known).then_some(value), stamp))
}

/// `shown` med objektene i `next` flettet inn, eller `None` når endringene ikke passer.
/// Grensesnittet gjør det samme i `ui/src/listChanges.ts`; differensialtesten bruker denne.
#[cfg(test)]
pub(crate) fn apply_objects(shown: &[ObjectDto], next: &ObjectList) -> Option<Vec<ObjectDto>> {
    let ObjectList::Changes { changed, removed, order } = next else {
        let ObjectList::All { items } = next else { unreachable!() };
        return Some(items.clone());
    };
    let had: HashSet<u64> = shown.iter().map(|o| o.id).collect();
    if removed.iter().any(|id| !had.contains(id)) {
        return None;
    }
    let replaced: HashMap<u64, &ObjectDto> = changed.iter().map(|o| (o.id, o)).collect();
    let mut out: Vec<ObjectDto> = shown
        .iter()
        .filter(|o| !removed.contains(&o.id))
        .map(|o| (*replaced.get(&o.id).unwrap_or(&o)).clone())
        .collect();
    out.extend(changed.iter().filter(|o| !had.contains(&o.id)).cloned());
    let Some(order) = order else { return Some(out) };
    if order.len() != out.len() {
        return None;
    }
    let by_id: HashMap<u64, &ObjectDto> = out.iter().map(|o| (o.id, o)).collect();
    order.iter().map(|id| by_id.get(id).map(|o| (*o).clone())).collect()
}

/// Som [`apply_objects`], for radene.
#[cfg(test)]
pub(crate) fn apply_rows(shown: &[CasRowDto], next: &RowList) -> Option<Vec<CasRowDto>> {
    let RowList::Changes { len, changed } = next else {
        let RowList::All { items } = next else { unreachable!() };
        return Some(items.clone());
    };
    let mut out: Vec<Option<CasRowDto>> = shown
        .iter()
        .take(*len)
        .cloned()
        .map(Some)
        .chain(std::iter::repeat(None))
        .take(*len)
        .collect();
    for RowAt { index, row } in changed {
        *out.get_mut(*index)? = Some(row.clone());
    }
    out.into_iter().collect()
}

impl Host {
    /// Det listene i øyeblikksbildet hører til nå.
    fn scope(&self) -> Scope {
        let surface = &self.session.surface;
        Scope {
            document: self.session.document_generation,
            task: self.active_task_id(),
            surface: self.session.selected_surface(),
            generation: surface.generation,
            history: surface.history_moves,
        }
    }

    /// Innholdet slik det vises nå, med objektene og radene som endringer siden merkene i
    /// `known`. Endrer ikke dokumentet, bare hva motoren husker at den har sendt.
    pub fn snapshot(&mut self, known: &Known) -> Result<Snapshot, ErrorDto> {
        let scope = self.scope();
        let (objects, objects_base) = objects_since(
            self.sent.objects.as_ref(),
            &known.objects,
            scope,
            self.session.objects(),
        )?;
        let (cas_rows, rows_base) =
            rows_since(self.sent.rows.as_ref(), &known.cas_rows, scope, self.session.cas_rows())?;
        let (subtasks, subtasks_stamp) = unless_known(self.session.subtasks(), &known.subtasks)?;
        let (tools, tools_stamp) = unless_known(self.custom_tools(), &known.tools)?;
        let snapshot = Snapshot {
            objects_stamp: objects_base.stamp.clone(),
            objects,
            document: self.document_state(),
            tasks: self.task_list(),
            cas_stamp: rows_base.stamp.clone(),
            cas_rows,
            subtasks,
            subtasks_stamp,
            tools,
            tools_stamp,
        };
        // Først når alt er regnet ut: feiler noe over, gjelder det forrige merket fortsatt.
        self.sent = Sent { objects: Some(objects_base), rows: Some(rows_base) };
        Ok(snapshot)
    }
}

#[cfg(test)]
mod differential;

#[derive(Deserialize)]
struct Arguments {
    #[serde(default)]
    known: Known,
}

pub(crate) fn rpc(host: &mut Host, args: Value) -> Result<Value, Message> {
    let a: Arguments = arguments(args)?;
    reply(host.snapshot(&a.known)?)
}
