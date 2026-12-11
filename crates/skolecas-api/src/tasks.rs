//! Oppgavene i dokumentet (docs/besvarelse.md, P1). Hver oppgave er en egen [`Session`] med sine
//! flater, CAS-logger, angrehistorikk, regneark, Python og navn. Den aktive står i
//! [`Host::session`], så alle kommandoene virker på den; de andre er parkert her til de velges.
//! Byttet flytter hele økta, så ingenting går tapt, heller ikke angrehistorikken.
//!
//! Det som gjelder hele dokumentet, står også her: rekkefølgen og navnene, toppteksten, tittelen
//! og om listen er lagret. Om innholdet i én oppgave er lagret, vet økta selv.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_doc::{
    Document, Header, MAX_TASK_NAME_CHARS, MAX_TASKS, Metadata, Task, UnknownFields,
};
use skolecas_expr::{Message, msg};

use crate::wire::{arguments, reply};
use crate::{Host, Session, SurfaceKind};

const NOT_FOUND: Message = msg!("task.notFound");

/// Én oppgave i fanelisten.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskDto {
    pub id: u64,
    pub name: String,
    /// Oppgaven har ikke noe innhold; den kan slettes uten å spørre.
    pub empty: bool,
    /// Deloppgavene som mangler tekstsvar (K9), i rekkefølgen de står; fanen får en prikk når
    /// listen ikke er tom. Regnes også for parkerte oppgaver.
    pub missing: Vec<String>,
}

/// Oppgavene i fanerekkefølge og hvilken som er valgt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskList {
    pub tasks: Vec<TaskDto>,
    pub active: u64,
    /// Navnet på oppgaven `task_restore` gir tilbake, når det er en.
    pub restorable: Option<String>,
}

/// En oppgave med økta si. Økta til den aktive står i `Host::session`; her er plassen da tom.
struct Slot {
    id: u64,
    name: String,
    session: Option<Session>,
}

/// Den sist slettede oppgaven, med plassen den hadde.
struct Deleted {
    index: usize,
    slot: Slot,
}

pub(crate) struct Tasks {
    /// I fanerekkefølge. Alltid minst én.
    list: Vec<Slot>,
    active: usize,
    /// Øker når listen endres (ny, nytt navn, sletting, flytting), ikke når en annen velges.
    revision: u64,
    /// `revision` slik den sist ble lagret eller åpnet; `None` når listen ikke er lagret.
    saved: Option<u64>,
    pub(crate) header: Header,
    /// CAS-loggen legges ved PDF-en (Q8).
    pub(crate) cas_log_attached: bool,
    /// Tittelen og tidsstemplene fra filen.
    pub(crate) metadata: Metadata,
    /// Felt fra en nyere versjon på toppnivået i filen; skrives tilbake uendret.
    unknown: UnknownFields,
    /// Skiller dokumentet fra det forrige; nytt bare når hele dokumentet byttes ut.
    generation: u64,
    /// Kan gis tilbake med `task_restore` til dokumentet byttes ut. Lagres ikke.
    deleted: Option<Deleted>,
}

impl Tasks {
    /// Én oppgave, den aktive, med navnet `name`.
    pub(crate) fn new(name: String) -> Tasks {
        Tasks {
            list: vec![Slot { id: next_task_id(), name, session: None }],
            active: 0,
            revision: 0,
            saved: Some(0),
            header: Header::default(),
            cas_log_attached: false,
            // Med tidsstemplene satt til nå.
            metadata: Document::new("").metadata,
            unknown: UnknownFields::new(),
            generation: crate::settings::next_generation(),
            deleted: None,
        }
    }

    pub(crate) fn changed(&mut self) {
        self.revision += 1;
    }

    fn index_of(&self, id: u64) -> Result<usize, Message> {
        self.list.iter().position(|slot| slot.id == id).ok_or(NOT_FOUND)
    }

    /// Nummeret på hele dokumentet; nytt etter «Ny», «Åpne» og gjenoppretting.
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// Er listen (rekkefølge og navn) lagret?
    pub(crate) fn list_saved(&self) -> bool {
        self.saved == Some(self.revision)
    }
}

/// En id ingen annen oppgave har hatt mens appen har kjørt, heller ikke i et tidligere dokument.
/// Da kan et kall sendt fra en oppgave i forrige dokument aldri forveksles med en i dette.
fn next_task_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Navnet en ny oppgave får: «Oppgave n» på brukerens språk, med det første n fra antallet som
/// ikke er brukt.
fn default_name(language: &str, taken: &[&str]) -> String {
    // Blant `taken.len() + 1` numre er minst ett ledig; uten tekst for koden blir alle like, og
    // da får den samme navnet som en annen.
    let first = taken.len() + 1;
    let name = |n: usize| msg!("task.defaultName", n = n).in_language(language);
    (first..=first + taken.len())
        .map(name)
        .find(|candidate| !taken.contains(&candidate.as_str()))
        .unwrap_or_else(|| name(first))
}

/// Navnet etter `previous` når det slutter på et tall: «Oppgave 3» gir «Oppgave 4», «3.22» gir
/// «3.23» og «3.9» gir «3.10» (agentens forslag, godtatt av brukeren 2026-12-10). Er navnet tatt,
/// prøves de neste tallene. `None` når navnet ikke slutter på et tall, eller tallet blir for langt.
fn next_name(previous: &str, taken: &[&str]) -> Option<String> {
    let digits = previous.chars().rev().take_while(char::is_ascii_digit).count();
    let (stem, number) = previous.split_at(previous.len() - digits);
    // Tomt (ingen sifre) eller for stort til u64 gir ingen.
    let number: u64 = number.parse().ok()?;
    // Blant `taken.len() + 1` tall er minst ett ledig.
    for step in 1..=taken.len() as u64 + 1 {
        // Ledende nuller beholdes: «Oppgave 09» gir «Oppgave 10», «1.01» gir «1.02».
        let name = format!("{stem}{:0digits$}", number.checked_add(step)?);
        if name.chars().count() > MAX_TASK_NAME_CHARS {
            return None;
        }
        if !taken.contains(&name.as_str()) {
            return Some(name);
        }
    }
    None
}

fn clean_name(name: &str) -> Result<String, Message> {
    let name = name.trim();
    if name.is_empty() {
        return Err(msg!("task.emptyName"));
    }
    if name.chars().count() > MAX_TASK_NAME_CHARS {
        return Err(msg!("task.nameTooLong", max = MAX_TASK_NAME_CHARS));
    }
    Ok(name.to_owned())
}

impl Session {
    /// Har oppgaven ikke noe eleven kan miste: objekter, CAS-rader, celler og kolonnebredder i
    /// regnearket, panelinnstillinger (sannsynlighet), egne verktøy, perspektiver eller Python?
    pub(crate) fn is_blank(&self) -> bool {
        SurfaceKind::ALL.iter().all(|kind| {
            let c = self.construction_of(*kind);
            c.is_empty()
                && c.rows().is_empty()
                && c.sheet().cells().next().is_none()
                && c.column_widths().is_empty()
                && c.panel_state(crate::probability::PANEL).is_none()
        }) && self.tools.document.tools.is_empty()
            && self.perspectives.is_empty()
            && self.frame.python.as_ref().is_none_or(|p| p.text.trim().is_empty())
            // Elevens svar er innhold, også når merket det hørte til er borte (P4).
            && self.frame.answers.is_empty()
            && self.frame.figures.is_empty()
    }
}

impl Host {
    /// Den første oppgavens navn i et nytt dokument.
    pub(crate) fn first_task_name(&self) -> String {
        default_name(self.language().code(), &[])
    }

    /// En ny, tom økt med appens valg, språk, utsettelse og verktøybibliotek, og dokumentets
    /// valg.
    pub(crate) fn fresh_session(&self) -> Session {
        let mut session = Session::new();
        session.set_defer_policy(Some(skolecas_geo::DeferPolicy::default()));
        self.configure(&mut session);
        session
    }

    /// Gi `session` det som er felles for alle oppgavene: standardvalgene slik den aktive har dem
    /// (eksamen kan ha tatt bort fritekst der), språket og biblioteket.
    fn configure(&self, session: &mut Session) {
        session.set_defaults(self.session.defaults.clone());
        session.set_language(self.language());
        session.tools.library = self.session.tools.library.clone();
    }

    /// Alle øktene: den aktive, de parkerte og den slettede.
    pub(crate) fn each_session(&mut self, mut f: impl FnMut(&mut Session)) {
        f(&mut self.session);
        let parked = self.tasks.list.iter_mut().filter_map(|slot| slot.session.as_mut());
        let deleted = self.tasks.deleted.iter_mut().filter_map(|d| d.slot.session.as_mut());
        parked.chain(deleted).for_each(f);
    }

    /// Øktene i fanerekkefølge, med navnene.
    pub(crate) fn sessions(&self) -> impl Iterator<Item = (&str, &Session)> {
        self.tasks
            .list
            .iter()
            .map(|slot| (slot.name.as_str(), slot.session.as_ref().unwrap_or(&self.session)))
    }

    /// Er `id` en annen oppgave enn den valgte: en parkert, den slettede eller en fra et dokument
    /// som er byttet ut? Et kall grensesnittet sendte fra den, ville ellers truffet den valgte (se
    /// `rpc::call`). Id-ene brukes aldri på nytt (`next_task_id`), så en ukjent id er aldri den valgte.
    pub(crate) fn is_other_task(&self, id: u64) -> bool {
        id != self.active_task_id()
    }

    /// Id-en til oppgaven som er valgt.
    pub(crate) fn active_task_id(&self) -> u64 {
        self.tasks.list[self.tasks.active].id
    }

    /// Hører oppgaven `id` til dokumentet som er åpent (også den sist slettede)? Id-er brukes aldri
    /// om igjen, så en id fra et dokument som er byttet ut, gir nei.
    pub(crate) fn is_task_of_document(&self, id: u64) -> bool {
        self.tasks.list.iter().any(|slot| slot.id == id)
            || self.tasks.deleted.as_ref().is_some_and(|deleted| deleted.slot.id == id)
    }

    pub fn task_list(&self) -> TaskList {
        let tasks = self.tasks.list.iter().map(|slot| {
            let session = slot.session.as_ref().unwrap_or(&self.session);
            TaskDto {
                id: slot.id,
                name: slot.name.clone(),
                empty: session.is_blank(),
                missing: session.missing_answers(),
            }
        });
        TaskList {
            tasks: tasks.collect(),
            active: self.tasks.list[self.tasks.active].id,
            restorable: self.tasks.deleted.as_ref().map(|d| d.slot.name.clone()),
        }
    }

    /// Gjør oppgave nummer `index` aktiv. Bevegelsen som pågikk, avsluttes først. Feil når det
    /// ikke finnes noen parkert økt på plassen.
    fn activate(&mut self, index: usize) -> Result<(), Message> {
        if index == self.tasks.active {
            return Ok(());
        }
        let incoming =
            self.tasks.list.get_mut(index).and_then(|slot| slot.session.take()).ok_or(NOT_FOUND)?;
        let outgoing = self.swap_session(incoming);
        self.tasks.list[self.tasks.active].session = Some(outgoing);
        self.tasks.active = index;
        Ok(())
    }

    /// Gjør `incoming` til den aktive økten og gi tilbake den forrige. Utklippet hører til
    /// appen, ikke oppgaven, og følger med.
    fn swap_session(&mut self, mut incoming: Session) -> Session {
        self.session.end_gesture();
        incoming.clipboard = std::mem::take(&mut self.session.clipboard);
        self.animation.clear();
        std::mem::replace(&mut self.session, incoming)
    }

    pub fn task_select(&mut self, id: u64) -> Result<TaskList, Message> {
        let index = self.tasks.index_of(id)?;
        self.activate(index)?;
        Ok(self.task_list())
    }

    /// Legg til en tom oppgave etter den aktive, og velg den.
    pub fn task_add(&mut self, name: Option<&str>) -> Result<TaskList, Message> {
        if self.tasks.list.len() >= MAX_TASKS {
            return Err(msg!("task.tooMany", max = MAX_TASKS));
        }
        let name = match name {
            Some(name) => clean_name(name)?,
            None => {
                let taken: Vec<&str> = self.tasks.list.iter().map(|s| s.name.as_str()).collect();
                // Den nye fanen kommer etter den aktive og fortsetter tallet i navnet dens.
                let previous = &self.tasks.list[self.tasks.active].name;
                next_name(previous, &taken)
                    .unwrap_or_else(|| default_name(self.language().code(), &taken))
            }
        };
        let mut session = self.fresh_session();
        // Valgene gjelder hele dokumentet.
        session.set_settings(self.session.settings());
        // Filen hører til dokumentet: «Lagre» skal ikke spørre etter en ny bare fordi den nye
        // oppgaven er valgt.
        match self.path() {
            Some(path) => session.kept_in(path.to_owned()),
            None => session.forget_changes(),
        }
        let id = next_task_id();
        let index = self.tasks.active + 1;
        self.tasks.list.insert(index, Slot { id, name, session: Some(session) });
        self.tasks.changed();
        self.activate(index)?;
        Ok(self.task_list())
    }

    pub fn task_rename(&mut self, id: u64, name: &str) -> Result<TaskList, Message> {
        let index = self.tasks.index_of(id)?;
        let name = clean_name(name)?;
        if self.tasks.list[index].name != name {
            self.tasks.list[index].name = name;
            self.tasks.changed();
        }
        Ok(self.task_list())
    }

    /// Flytt oppgaven til plass `to` (fra 0) i listen.
    pub fn task_move(&mut self, id: u64, to: usize) -> Result<TaskList, Message> {
        let from = self.tasks.index_of(id)?;
        let to = to.min(self.tasks.list.len() - 1);
        if from != to {
            let active = self.tasks.list[self.tasks.active].id;
            let slot = self.tasks.list.remove(from);
            self.tasks.list.insert(to, slot);
            self.tasks.active = self.tasks.index_of(active)?;
            self.tasks.changed();
        }
        Ok(self.task_list())
    }

    /// Slett oppgaven. Den kan gis tilbake med [`Host::task_restore`] til neste sletting eller til
    /// dokumentet byttes ut; den siste oppgaven kan ikke slettes.
    pub fn task_delete(&mut self, id: u64) -> Result<TaskList, Message> {
        let index = self.tasks.index_of(id)?;
        if self.tasks.list.len() == 1 {
            return Err(msg!("task.last"));
        }
        if index == self.tasks.active {
            // Naboen til høyre, eller til venstre for den siste.
            self.activate(if index + 1 < self.tasks.list.len() { index + 1 } else { index - 1 })?;
        }
        let slot = self.tasks.list.remove(index);
        if self.tasks.active > index {
            self.tasks.active -= 1;
        }
        self.tasks.deleted = Some(Deleted { index, slot });
        self.tasks.changed();
        Ok(self.task_list())
    }

    /// Gi tilbake den sist slettede oppgaven, på plassen den hadde, og velg den.
    pub fn task_restore(&mut self) -> Result<TaskList, Message> {
        // Sjekkes før angreplassen tømmes, så oppgaven fortsatt kan gis tilbake senere.
        if self.tasks.deleted.is_some() && self.tasks.list.len() >= MAX_TASKS {
            return Err(msg!("task.tooMany", max = MAX_TASKS));
        }
        let Some(Deleted { index, slot }) = self.tasks.deleted.take() else {
            return Err(msg!("task.nothingDeleted"));
        };
        let index = index.min(self.tasks.list.len());
        self.tasks.list.insert(index, slot);
        if self.tasks.active >= index {
            self.tasks.active += 1;
        }
        self.tasks.changed();
        self.activate(index)?;
        Ok(self.task_list())
    }

    /// Nummeret på hele dokumentets innhold: alle oppgavene, rekkefølgen, navnene, toppteksten
    /// og vedleggsvalget. Er det samme nummer, er innholdet det samme. Hvilken oppgave som er valgt,
    /// teller ikke.
    pub fn document_revision(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        let header = &self.tasks.header;
        (&header.candidate, &header.subject, &header.date).hash(&mut hasher);
        self.tasks.cas_log_attached.hash(&mut hasher);
        for (slot, (name, session)) in self.tasks.list.iter().zip(self.sessions()) {
            (slot.id, name, session.document_revision()).hash(&mut hasher);
        }
        hasher.finish()
    }

    /// Er noe i dokumentet endret siden det ble lagret eller åpnet?
    pub fn dirty(&self) -> bool {
        !self.tasks.list_saved() || self.sessions().any(|(_, session)| session.dirty())
    }

    /// Innholdet i den formen det lagres: alle oppgavene, med valgene fra den aktive.
    pub fn to_document(&self) -> Result<Document, Message> {
        let mut document = Document {
            metadata: self.tasks.metadata.clone(),
            header: self.tasks.header.clone(),
            cas_log_attached: self.tasks.cas_log_attached,
            unknown: self.tasks.unknown.clone(),
            ..Document::default()
        };
        if let Some(name) = self.document_state().name {
            document.metadata.title = name;
        }
        for (name, session) in self.sessions() {
            let mut task = session.to_task()?;
            task.name = name.to_owned();
            document.tasks.push(task);
        }
        let active = &document.tasks[self.tasks.active];
        document.settings = active.settings.clone();
        document.touch();
        Ok(document)
    }

    /// Bygg en økt per oppgave i `document`. Ingenting byttes før alle er lest.
    #[expect(clippy::expect_used, reason = "index går over 0..document.tasks.len()")]
    pub(crate) fn sessions_of(
        &self,
        document: &Document,
    ) -> Result<Vec<(String, Session)>, Message> {
        let mut out = Vec::with_capacity(document.tasks.len().max(1));
        for index in 0..document.tasks.len() {
            let task = document.task(index).expect("oppgaven finnes");
            let mut session = self.fresh_session();
            session.load_task_from(&task, document.format)?;
            out.push((task.name, session));
        }
        if out.is_empty() {
            // Et dokument uten oppgaver får én, så det er noe å skrive i.
            let mut session = self.fresh_session();
            let task = Task { settings: document.settings.clone(), ..Task::default() };
            session.load_task_from(&task, document.format)?;
            out.push((String::new(), session));
        }
        let first = self.first_task_name();
        for (name, _) in &mut out {
            if name.trim().is_empty() {
                name.clone_from(&first);
            }
        }
        Ok(out)
    }

    /// Erstatt alle oppgavene med `sessions`; den første blir valgt. Den slettede glemmes.
    #[expect(
        clippy::expect_used,
        reason = "sessions kommer fra sessions_of, som alltid gir minst én økt"
    )]
    pub(crate) fn replace_tasks(&mut self, sessions: Vec<(String, Session)>, document: &Document) {
        let mut tasks = Tasks::new(String::new());
        tasks.list.clear();
        for (name, session) in sessions {
            let id = next_task_id();
            tasks.list.push(Slot { id, name, session: Some(session) });
        }
        tasks.header = document.header.clone();
        tasks.cas_log_attached = document.cas_log_attached;
        tasks.metadata = document.metadata.clone();
        tasks.unknown = document.unknown.clone();
        let first = tasks.list[0].session.take().expect("ny økt");
        self.swap_session(first);
        self.tasks = tasks;
    }

    /// Et nytt, tomt dokument med én oppgave.
    pub(crate) fn reset_tasks(&mut self) {
        let fresh = self.fresh_session();
        self.swap_session(fresh);
        self.tasks = Tasks::new(self.first_task_name());
    }

    /// Alt er lagret i `path` eller lest derfra.
    pub(crate) fn kept_in(&mut self, path: &std::path::Path) {
        self.each_session(|session| session.kept_in(path.to_owned()));
        self.tasks.saved = Some(self.tasks.revision);
    }

    /// Merk dokumentet som ulagret, f.eks. etter gjenoppretting.
    pub(crate) fn mark_unsaved(&mut self) {
        self.each_session(Session::mark_unsaved);
        self.tasks.saved = None;
    }
}

#[derive(Deserialize)]
struct Id {
    id: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Add {
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct Rename {
    id: u64,
    name: String,
}

#[derive(Deserialize)]
struct Move {
    id: u64,
    to: usize,
}

pub(crate) fn handles(command: &str) -> bool {
    command.starts_with("task_")
}

pub(crate) fn rpc(host: &mut Host, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "task_list" => reply(host.task_list()),
        "task_select" => reply(host.task_select(arguments::<Id>(args)?.id)?),
        "task_add" => reply(host.task_add(arguments::<Add>(args)?.name.as_deref())?),
        "task_rename" => {
            let a: Rename = arguments(args)?;
            reply(host.task_rename(a.id, &a.name)?)
        }
        "task_move" => {
            let a: Move = arguments(args)?;
            reply(host.task_move(a.id, a.to)?)
        }
        "task_delete" => reply(host.task_delete(arguments::<Id>(args)?.id)?),
        "task_restore" => reply(host.task_restore()?),
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}
