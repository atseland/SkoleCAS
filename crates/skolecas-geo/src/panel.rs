//! Tilstanden til paneler som ikke er objekter (f.eks. sannsynlighetspanelet), lagret som tekst.
//!
//! Den ligger i konstruksjonen så den deler angrelogg og «ulagret»-merke med resten av
//! dokumentet. Konstruksjonen tolker den ikke.

use crate::Construction;

impl Construction {
    /// Tilstanden til panelet `key`.
    pub fn panel_state(&self, key: &str) -> Option<&str> {
        self.state.panels.get(key).map(String::as_str)
    }

    /// Sett tilstanden til panelet `key`, som ett angresteg. Uendret tilstand gjør ingenting.
    pub fn set_panel_state(&mut self, key: &str, value: String) {
        // Lukningen kan ikke feile.
        let _ = self.edit(|state| {
            state.panels.insert(key.to_owned(), value);
            Ok(())
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::Construction;

    #[test]
    fn changes_are_undoable() {
        let mut c = Construction::new();
        let start = c.revision();
        c.set_panel_state("p", "1".to_owned());
        let changed = c.revision();
        assert_ne!(changed, start);
        c.set_panel_state("p", "1".to_owned());
        assert_eq!(c.revision(), changed);
        assert!(c.undo());
        assert_eq!((c.panel_state("p"), c.revision()), (None, start));
        assert!(c.redo());
        assert_eq!(c.panel_state("p"), Some("1"));
    }
}
