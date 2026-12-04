//! Dokumentet til og fra [`Document`] og fil.

use super::*;

impl Session {
    /// Innholdet i den formen det lagres.
    pub fn to_document(&self) -> Result<Document, Message> {
        let mut out = self.frame.clone();
        if let Some(name) = self.document_state().name {
            out.metadata.title = name;
        }
        out.settings.language = self.language;
        document::write(&self.construction, &self.cas_rows(), &mut out)?;
        self.write_dynamics(&mut out)?;
        self.write_custom_tools(&mut out)?;
        out.touch();
        Ok(out)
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
        let construction = document::read(&frame)?;
        frame.objects.clear();
        frame.cas_rows.clear();
        self.construction = construction;
        self.draw_cache.get_mut().clear();
        self.read_dynamics(&frame);
        self.read_custom_tools(&frame);
        frame.custom_tools = None;
        self.protocol_step = None;
        self.frame = frame;
        self.saved_revision = Some(self.revision());
        self.generation = settings::next_generation();
        self.tool = None;
        self.space_tool = None;
        self.gesture = None;
        self.path = None;
        Ok(())
    }

    /// Merk innholdet som ulagret, f.eks. etter gjenoppretting.
    pub fn mark_unsaved(&mut self) {
        self.saved_revision = None;
    }

    /// Tomt dokument.
    pub fn new_document(&mut self) {
        let mut construction = Construction::new();
        self.defaults.configure(&mut construction);
        self.construction = construction;
        self.draw_cache.get_mut().clear();
        self.frame = settings::fresh_document(&self.defaults);
        self.read_dynamics(&Document::default());
        self.read_custom_tools(&Document::default());
        self.protocol_step = None;
        self.saved_revision = Some(self.revision());
        self.generation = settings::next_generation();
        self.tool = None;
        self.space_tool = None;
        self.gesture = None;
        self.path = None;
    }

    /// Lagre til en fil brukeren har valgt.
    pub fn save_to(&mut self, path: PathBuf) -> Result<(), Message> {
        self.end_gesture();
        document::check_saveable(&self.construction)?;
        let mut out = self.to_document()?;
        if let Some(stem) = path.file_stem() {
            out.metadata.title = stem.to_string_lossy().into_owned();
        }
        skolecas_doc::save(&out, &path).map_err(Reason::reason)?;
        self.frame.metadata = out.metadata;
        self.path = Some(path);
        self.saved_revision = Some(self.revision());
        Ok(())
    }

    pub fn open(&mut self, path: PathBuf) -> Result<(), Message> {
        let source = skolecas_doc::load(&path).map_err(Reason::reason)?;
        self.load_document(&source)?;
        self.path = Some(path);
        Ok(())
    }
}
