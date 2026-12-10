//! Alt grensesnittet viser av innholdet etter en endring, i ett svar. Lister som sjelden endres,
//! sendes bare når de er andre enn dem spørreren oppgir at den har.

use crate::wire::{arguments, reply};
use std::hash::{DefaultHasher, Hash, Hasher};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_expr::Message;

use crate::errors::Reason;

use crate::{CasRowDto, DocumentState, ErrorDto, Host, ObjectDto, Subtasks, TaskList, ToolShelves};

/// Merkene på listene spørreren har fra før; tom tekst betyr ingen.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Known {
    pub cas_rows: String,
    pub tools: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub objects: Vec<ObjectDto>,
    pub document: DocumentState,
    /// Oppgavene i dokumentet, til fanene.
    pub tasks: TaskList,
    /// CAS-radene, eller ingenting når spørreren har dem.
    pub cas_rows: Option<Vec<CasRowDto>>,
    pub cas_stamp: String,
    /// Deloppgavene i den valgte oppgaven og neste ledige merke (P3).
    pub subtasks: Subtasks,
    /// Verktøyene brukeren har laget, eller ingenting når spørreren har dem.
    pub tools: Option<ToolShelves>,
    pub tools_stamp: String,
}

/// Verdien når den er en annen enn den med merket `known`, og merket den har nå.
fn unless_known<T: Serialize>(value: T, known: &str) -> Result<(Option<T>, String), Message> {
    let mut hasher = DefaultHasher::new();
    serde_json::to_string(&value).map_err(Reason::reason)?.hash(&mut hasher);
    let stamp = format!("{:016x}", hasher.finish());
    Ok(((stamp != known).then_some(value), stamp))
}

impl Host {
    /// Innholdet slik det vises nå. Endrer ingenting.
    pub fn snapshot(&self, known: &Known) -> Result<Snapshot, ErrorDto> {
        let (cas_rows, cas_stamp) = unless_known(self.session.cas_rows(), &known.cas_rows)?;
        let (tools, tools_stamp) = unless_known(self.custom_tools(), &known.tools)?;
        Ok(Snapshot {
            objects: self.session.objects(),
            document: self.document_state(),
            tasks: self.task_list(),
            cas_rows,
            cas_stamp,
            subtasks: self.session.subtasks(),
            tools,
            tools_stamp,
        })
    }
}

#[derive(Deserialize)]
struct Arguments {
    #[serde(default)]
    known: Known,
}

pub(crate) fn rpc(host: &mut Host, args: Value) -> Result<Value, Message> {
    let a: Arguments = arguments(args)?;
    reply(host.snapshot(&a.known)?)
}
