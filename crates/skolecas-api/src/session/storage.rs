//! Én oppgave til og fra [`Task`]. Filen og hele dokumentet eies av [`crate::Host`]; her står
//! bare hvilken fil oppgaven hører til og om innholdet er lagret.

use super::*;
use skolecas_doc::FormatVersion;

/// Filen oppgaven hører til, og hvilket innhold som regnes som lagret.
pub(super) struct FileStatus {
    path: Option<PathBuf>,
    /// Nummeret på innholdet slik det sist ble lagret eller åpnet.
    saved: Option<u64>,
}

impl FileStatus {
    /// En oppgave uten fil som ingen har endret siden innholdet `revision`.
    pub(super) fn untouched(revision: u64) -> FileStatus {
        FileStatus { path: None, saved: Some(revision) }
    }

    pub(super) fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Er innholdet `revision` det som sist ble lagret eller åpnet?
    pub(super) fn holds(&self, revision: u64) -> bool {
        self.saved == Some(revision)
    }
}

impl Session {
    /// Oppgaven i den formen den lagres, med valgene. Navnet settes av [`crate::Host`].
    pub fn to_task(&self) -> Result<Task, Message> {
        let mut out = self.frame.clone();
        out.settings.language = self.language;
        for kind in SurfaceKind::ALL {
            let results = self.cas_rows_of(kind);
            let content = document::content_mut(&mut out, kind);
            document::write(self.construction_of(kind), &results, content)?;
        }
        document::write_panels(self.construction_of(SurfaceKind::Plane), &mut out)?;
        self.write_dynamics(&mut out)?;
        self.write_custom_tools(&mut out)?;
        self.preserved.restore(&self.frame, self.constructions(), &mut out);
        Ok(out)
    }

    /// Oppgaven som et dokument med bare den. Til tester og eksport av én oppgave.
    pub fn to_document(&self) -> Result<skolecas_doc::Document, Message> {
        let mut document = skolecas_doc::Document::of_task(self.to_task()?);
        document.touch();
        Ok(document)
    }

    /// Konstruksjonene til 2D og 3D, i den rekkefølgen.
    pub(crate) fn constructions(&self) -> [&Construction; 2] {
        SurfaceKind::ALL.map(|kind| self.construction_of(kind))
    }

    /// Erstatt innholdet med en oppgave i gjeldende format. Se [`Session::load_task_from`].
    pub fn load_task(&mut self, source: &Task) -> Result<(), Message> {
        self.load_task_from(source, FormatVersion::CURRENT)
    }

    /// Erstatt innholdet med den første oppgaven i `document`. Til tester.
    pub fn load_document(&mut self, document: &skolecas_doc::Document) -> Result<(), Message> {
        let task = document
            .task(0)
            .unwrap_or_else(|| Task { settings: document.settings.clone(), ..Task::default() });
        self.load_task_from(&task, document.format)
    }

    /// Erstatt innholdet med `source`, lest fra en fil i `format`. Angrehistorikken tømmes, og
    /// oppgaven regnes som lagret uten fil. Ved feil endres ingenting.
    pub fn load_task_from(&mut self, source: &Task, format: FormatVersion) -> Result<(), Message> {
        // Objekter med navnet til en kommando får nytt navn.
        let mut frame = crate::legacy_names::repaired(source).into_owned();
        // Filer uten egne valg får appens, så de ikke bytter avrunding eller vinkelenhet.
        if !frame.settings.chosen {
            self.defaults.write(&mut frame);
        }
        // Begge flatene leses før noe byttes, så en feil ikke etterlater halve oppgaven.
        let mut plane = document::read(&frame, SurfaceKind::Plane, format)?;
        let mut space = document::read(&frame, SurfaceKind::Space, format)?;
        self.preserved = Preserved::of(&frame, [&plane, &space]);
        frame.plane = Default::default();
        frame.space = Default::default();
        give_loaded_rows(&mut plane);
        give_loaded_rows(&mut space);
        self.replace_surfaces(plane, space);
        self.read_dynamics(&frame);
        self.read_custom_tools(&frame);
        frame.custom_tools = None;
        self.frame = frame;
        self.format = format;
        self.sync_search_view();
        self.file = FileStatus::untouched(self.document_revision());
        Ok(())
    }

    /// Nye flater med innholdet `plane` og `space`: alt som hørte til de gamle (verktøy, spor,
    /// tegnebuffer) er borte, og 2D er valgt.
    fn replace_surfaces(&mut self, plane: Construction, space: Construction) {
        self.surface = Surface::with(plane);
        self.parked = Surface::with(space);
        self.selected = SurfaceKind::Plane;
        self.document_generation = settings::next_generation();
    }

    /// Merk innholdet som ulagret, f.eks. etter gjenoppretting.
    pub fn mark_unsaved(&mut self) {
        self.file.saved = None;
    }

    /// Innholdet slik det er nå, er lagret i eller lest fra `path`.
    pub(crate) fn kept_in(&mut self, path: PathBuf) {
        self.file = FileStatus { path: Some(path), saved: Some(self.document_revision()) };
    }

    /// Innholdet slik det er nå, regnes som uendret (en ny oppgave uten fil ennå).
    pub(crate) fn forget_changes(&mut self) {
        let path = self.file.path.take();
        self.file = FileStatus { path, saved: Some(self.document_revision()) };
    }

    /// Tom oppgave.
    pub fn new_document(&mut self) {
        let [plane, space] = SurfaceKind::ALL.map(|kind| {
            let mut construction = Construction::new_in(kind.dimension());
            self.defaults.configure(&mut construction);
            construction
        });
        self.replace_surfaces(plane, space);
        self.frame = settings::fresh_document(&self.defaults);
        self.format = FormatVersion::CURRENT;
        self.sync_search_view();
        self.preserved = Preserved::default();
        self.read_dynamics(&Task::default());
        self.read_custom_tools(&Task::default());
        self.file = FileStatus::untouched(self.document_revision());
    }
}

/// Objekter ingen rad eier (laget i Utforsk i en eldre fil), får hver sin rad slik et objekt
/// fra Python eller regnearket gjør, så loggen eier alt. Det er en del av innlastingen, ikke
/// et angresteg.
fn give_loaded_rows(c: &mut Construction) {
    let rows = document::rows(c);
    // Foreldre før barn: en rad ser bare oppover (R-b), og et objekt kan være redefinert til
    // å bruke et som ble laget senere.
    let all: Vec<ObjectId> = c.topological_order();
    let mut given = rows.clone();
    cas_rows::give_rows(c, &mut given, &all);
    if given.len() != rows.len() {
        c.set_rows(given.iter().map(document::text_row).collect());
        c.clear_history();
    }
}
