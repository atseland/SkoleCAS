//! Dokumentet til og fra [`Document`] og fil.

use super::*;

/// Filen dokumentet hører til, og hvilket innhold som regnes som lagret.
pub(super) struct FileStatus {
    path: Option<PathBuf>,
    /// Nummeret på innholdet slik det sist ble lagret eller åpnet.
    saved: Option<u64>,
}

impl FileStatus {
    /// Et dokument uten fil som ingen har endret siden innholdet `revision`.
    pub(super) fn untouched(revision: u64) -> FileStatus {
        FileStatus { path: None, saved: Some(revision) }
    }

    /// Innholdet `revision` er skrevet til eller lest fra `path`.
    fn kept_in(path: PathBuf, revision: u64) -> FileStatus {
        FileStatus { path: Some(path), saved: Some(revision) }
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
    /// Innholdet i den formen det lagres.
    pub fn to_document(&self) -> Result<Document, Message> {
        let mut out = self.frame.clone();
        if let Some(name) = self.document_state().name {
            out.metadata.title = name;
        }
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
        out.touch();
        Ok(out)
    }

    /// Konstruksjonene til 2D og 3D, i den rekkefølgen.
    pub(crate) fn constructions(&self) -> [&Construction; 2] {
        SurfaceKind::ALL.map(|kind| self.construction_of(kind))
    }

    /// Erstatt innholdet med et dokument. Angrehistorikken tømmes, og dokumentet regnes som lagret
    /// uten fil. Ved feil endres ingenting.
    pub fn load_document(&mut self, source: &Document) -> Result<(), Message> {
        // Objekter med navnet til en kommando får nytt navn.
        let mut frame = crate::legacy_names::repaired(source).into_owned();
        // Filer uten egne valg får appens, så de ikke bytter avrunding eller vinkelenhet.
        if !frame.settings.chosen {
            self.defaults.write(&mut frame);
        }
        // Begge flatene leses før noe byttes, så en feil ikke etterlater halve dokumentet.
        let mut plane = document::read(&frame, SurfaceKind::Plane)?;
        let mut space = document::read(&frame, SurfaceKind::Space)?;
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

    /// Tomt dokument.
    pub fn new_document(&mut self) {
        let [plane, space] = SurfaceKind::ALL.map(|kind| {
            let mut construction = Construction::new_in(kind.dimension());
            self.defaults.configure(&mut construction);
            construction
        });
        self.replace_surfaces(plane, space);
        self.frame = settings::fresh_document(&self.defaults);
        self.sync_search_view();
        self.preserved = Preserved::default();
        self.read_dynamics(&Document::default());
        self.read_custom_tools(&Document::default());
        self.file = FileStatus::untouched(self.document_revision());
    }

    /// Lagre til en fil brukeren har valgt.
    pub fn save_to(&mut self, path: PathBuf) -> Result<(), Message> {
        self.end_gesture();
        for construction in self.constructions() {
            document::check_saveable(construction)?;
        }
        let mut out = self.to_document()?;
        if let Some(stem) = path.file_stem() {
            out.metadata.title = stem.to_string_lossy().into_owned();
        }
        skolecas_doc::save(&out, &path).map_err(Reason::reason)?;
        self.frame.metadata = out.metadata;
        self.file = FileStatus::kept_in(path, self.document_revision());
        Ok(())
    }

    pub fn open(&mut self, path: PathBuf) -> Result<(), Message> {
        let source = skolecas_doc::load(&path).map_err(Reason::reason)?;
        self.load_document(&source)?;
        self.file = FileStatus::kept_in(path, self.document_revision());
        Ok(())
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
