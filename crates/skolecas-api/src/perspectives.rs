//! Navngitte perspektiver: delappen, panelene og delingen, lagret med dokumentet eller for alle
//! dokumenter i appens datamappe.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::appdata::AppData;
use crate::{Host, LayoutState, Session};

const FILE: &str = "perspectives.json";
const MAX_NAME: usize = 60;
const MAX_KEPT: usize = 24;
const MAX_PANELS: usize = 16;
/// Navnet på kommandoene.
const PREFIX: &str = "perspective";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Perspective {
    pub name: String,
    pub layout: LayoutState,
}

/// Hvor et perspektiv lagres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    Document,
    App,
}

#[derive(Debug, Serialize)]
pub struct Perspectives {
    pub document: Vec<Perspective>,
    pub app: Vec<Perspective>,
}

/// Rett opp et perspektiv; `Err` når det ikke kan lagres.
fn cleaned(name: &str, mut layout: LayoutState) -> Result<Perspective, String> {
    let name: String =
        name.trim().chars().filter(|c| !c.is_control()).take(MAX_NAME).collect::<String>();
    if name.is_empty() {
        return Err("perspektivet må ha et navn".to_owned());
    }
    layout.panels.retain(|p| p.size.is_finite() && p.size > 0.0 && p.id.len() <= MAX_NAME);
    if layout.panels.is_empty() || layout.panels.len() > MAX_PANELS || layout.app.len() > MAX_NAME {
        return Err("oppsettet kan ikke lagres".to_owned());
    }
    Ok(Perspective { name, layout })
}

/// Legg inn, eller erstatt det med samme navn.
fn put(list: &mut Vec<Perspective>, perspective: Perspective) -> Result<(), String> {
    match list.iter().position(|p| p.name == perspective.name) {
        Some(at) => list[at] = perspective,
        None if list.len() >= MAX_KEPT => {
            return Err(format!("det kan lagres høyst {MAX_KEPT} perspektiver"));
        }
        None => list.push(perspective),
    }
    Ok(())
}

fn remove(list: &mut Vec<Perspective>, name: &str) -> bool {
    let before = list.len();
    list.retain(|p| p.name != name);
    list.len() != before
}

/// Perspektivene som lagres for alle dokumenter.
pub(crate) fn load(dir: &Path, files: &mut AppData) -> Vec<Perspective> {
    let stored: Vec<Value> = files.read(dir, FILE).unwrap_or_default();
    let count = stored.len();
    let found =
        sanitize(stored.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect());
    if found.len() < count {
        files.keep_copy(dir, FILE, &found);
    }
    found
}

/// Bare gyldige perspektiver, f.eks. fra en fil.
pub(crate) fn sanitize(found: Vec<Perspective>) -> Vec<Perspective> {
    let mut out = Vec::new();
    for p in found {
        if let Ok(p) = cleaned(&p.name, p.layout) {
            // Ved for mange beholdes de første.
            let _ = put(&mut out, p);
        }
    }
    out
}

impl Host {
    pub fn perspectives(&self) -> Perspectives {
        // --- skall --- appens perspektiver kan bære notater, så de skjules under eksamen.
        let app =
            if self.exam_hides_stored_text() { Vec::new() } else { self.perspectives.clone() };
        Perspectives { document: self.session.perspectives.clone(), app }
    }

    // --- skall ---
    fn app_perspectives_allowed(&self, scope: Scope) -> Result<(), String> {
        if scope == Scope::App && self.exam_hides_stored_text() {
            return Err(crate::exam_policy::PERSPECTIVES_HIDDEN.to_owned());
        }
        Ok(())
    }

    pub fn save_perspective(
        &mut self,
        name: &str,
        scope: Scope,
        layout: LayoutState,
    ) -> Result<Perspectives, String> {
        self.app_perspectives_allowed(scope)?;
        let perspective = cleaned(name, layout)?;
        match scope {
            Scope::Document => self.session.save_perspective(perspective)?,
            Scope::App => {
                let mut next = self.perspectives.clone();
                put(&mut next, perspective)?;
                self.write_perspectives(next)?;
            }
        }
        Ok(self.perspectives())
    }

    pub fn delete_perspective(&mut self, name: &str, scope: Scope) -> Result<Perspectives, String> {
        self.app_perspectives_allowed(scope)?;
        match scope {
            Scope::Document => self.session.delete_perspective(name),
            Scope::App => {
                let mut next = self.perspectives.clone();
                if remove(&mut next, name) {
                    self.write_perspectives(next)?;
                }
            }
        }
        Ok(self.perspectives())
    }

    /// Skriv perspektivene for alle dokumenter, og ta dem i bruk når det gikk.
    fn write_perspectives(&mut self, next: Vec<Perspective>) -> Result<(), String> {
        if let Some(dir) = &self.dir {
            let json = serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?;
            self.files.store(dir, FILE, &json)?;
        }
        self.perspectives = next;
        Ok(())
    }
}

impl Session {
    fn save_perspective(&mut self, perspective: Perspective) -> Result<(), String> {
        let mut next = self.perspectives.clone();
        put(&mut next, perspective)?;
        if next != self.perspectives {
            self.perspectives = next;
            self.frame_revision += 1;
        }
        Ok(())
    }

    fn delete_perspective(&mut self, name: &str) {
        if remove(&mut self.perspectives, name) {
            self.frame_revision += 1;
        }
    }
}

#[derive(Deserialize)]
struct Save {
    name: String,
    scope: Scope,
    layout: LayoutState,
}

#[derive(Deserialize)]
struct Delete {
    name: String,
    scope: Scope,
}

fn arguments<T: serde::de::DeserializeOwned>(args: Value) -> Result<T, String> {
    serde_json::from_value(args).map_err(|e| format!("ugyldige argumenter: {e}"))
}

pub(crate) fn handles(command: &str) -> bool {
    command.starts_with(PREFIX)
}

pub(crate) fn rpc(host: &mut Host, command: &str, args: Value) -> Result<Value, String> {
    let found = match command {
        "perspectives" => host.perspectives(),
        "perspective_save" => {
            let a: Save = arguments(args)?;
            host.save_perspective(&a.name, a.scope, a.layout)?
        }
        "perspective_delete" => {
            let a: Delete = arguments(args)?;
            host.delete_perspective(&a.name, a.scope)?
        }
        other => return Err(format!("ukjent kommando «{other}»")),
    };
    serde_json::to_value(found).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PanelSize;
    use std::fs;

    fn layout(ids: &[(&str, f64)]) -> LayoutState {
        LayoutState {
            app: "geometry".to_owned(),
            perspective: true,
            panels: ids
                .iter()
                .map(|(id, size)| PanelSize { id: (*id).to_owned(), size: *size })
                .collect(),
        }
    }

    #[test]
    fn document_perspectives_follow_the_file_and_app_ones_the_data_folder() {
        let dir = std::env::temp_dir().join(format!("skolecas-test-{}-views", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut host = Host::new(Some(dir.clone()));
        let mine = layout(&[("algebra", 1.0), ("graphics", 2.5)]);
        host.save_perspective(" Tegning ", Scope::Document, mine.clone()).unwrap();
        assert!(host.session.dirty());
        host.save_perspective("Felles", Scope::App, layout(&[("cas", 1.0)])).unwrap();
        assert!(host.save_perspective("  ", Scope::App, mine.clone()).is_err());
        assert!(host.save_perspective("tom", Scope::App, layout(&[])).is_err());
        let document = host.session.to_document().unwrap();
        host.session.new_document();
        assert!(host.perspectives().document.is_empty());
        host.session.load_document(&document).unwrap();
        let found = host.perspectives();
        assert_eq!(found.document, [Perspective { name: "Tegning".to_owned(), layout: mine }]);
        let again = Host::new(Some(dir.clone()));
        assert_eq!(again.perspectives().app.len(), 1);
        assert!(again.perspectives().document.is_empty());
        host.delete_perspective("Felles", Scope::App).unwrap();
        assert!(Host::new(Some(dir.clone())).perspectives().app.is_empty());
        let _ = fs::remove_dir_all(dir);
    }
}
