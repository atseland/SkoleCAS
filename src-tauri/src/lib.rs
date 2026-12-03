//! Tauri-skallet: tynne kommandoer rundt [`skolecas_api::rpc`], filvelgere, vindustittel og
//! automatisk sikkerhetskopi.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde_json::Value;
use skolecas_api::Host;
use skolecas_api::rpc::{self, FileChooser, lock};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_dialog::DialogExt;

mod menu;

const MAIN_WINDOW: &str = "main";
/// Hendelsen som ber grensesnittet spørre om ulagrede endringer.
const CLOSE_REQUESTED: &str = "close-requested";
/// Hvor ofte ulagrede endringer kopieres til side.
const AUTOSAVE_EVERY: Duration = Duration::from_secs(10);

struct AppState {
    host: Mutex<Host>,
    /// Tittelen vinduet har nå, så den bare settes når den endres.
    title: Mutex<String>,
}

fn sync_title(app: &AppHandle) {
    let state = app.state::<AppState>();
    let title = lock(&state.host).title();
    let mut shown = state.title.lock().unwrap_or_else(PoisonError::into_inner);
    if *shown != title
        && let Some(window) = app.get_webview_window(MAIN_WINDOW)
        // En tittel som ikke lar seg sette, er ikke verdt å avbryte for.
        && window.set_title(&title).is_ok()
    {
        *shown = title;
    }
}

/// Filvelgerne i operativsystemet. Må ikke brukes fra hovedtråden.
struct Dialogs<'a>(&'a AppHandle);

const FILTER: (&str, &[&str]) = ("SkoleCAS", &["skcas"]);
// --- sheet ---
const CSV_FILTER: (&str, &[&str]) = ("CSV", &["csv", "tsv", "txt"]);

impl FileChooser for Dialogs<'_> {
    fn open_path(&self) -> Option<PathBuf> {
        self.0.dialog().file().add_filter(FILTER.0, FILTER.1).blocking_pick_file()?.into_path().ok()
    }

    fn save_path(&self, suggested: &str) -> Option<PathBuf> {
        self.0
            .dialog()
            .file()
            .add_filter(FILTER.0, FILTER.1)
            .set_file_name(suggested)
            .blocking_save_file()?
            .into_path()
            .ok()
    }

    // --- sheet ---
    fn open_csv_path(&self) -> Option<PathBuf> {
        let dialog = self.0.dialog().file().add_filter(CSV_FILTER.0, CSV_FILTER.1);
        dialog.blocking_pick_file()?.into_path().ok()
    }

    fn save_csv_path(&self, suggested: &str) -> Option<PathBuf> {
        let dialog = self.0.dialog().file().add_filter(CSV_FILTER.0, CSV_FILTER.1);
        dialog.set_file_name(suggested).blocking_save_file()?.into_path().ok()
    }
}

/// Kommandoer uten filvelger. De kjøres på hovedtråden, så rekkefølgen er bevart.
#[tauri::command]
fn engine(app: AppHandle, command: String, args: Value) -> Result<Value, String> {
    let result = rpc::call(&mut lock(&app.state::<AppState>().host), &command, args);
    sync_title(&app);
    result
}

/// Kommandoer som kan vise en filvelger.
#[tauri::command]
async fn file(app: AppHandle, command: String, args: Value) -> Result<Value, String> {
    let state: State<'_, AppState> = app.state();
    let result = rpc::call_file(&state.host, &command, args, &Dialogs(&app));
    sync_title(&app);
    result
}

/// Lukk vinduet etter at brukeren har tatt stilling til ulagrede endringer. Vinduet blir stående
/// (`false`) hvis lagringen avbrytes.
#[tauri::command]
async fn close_window(app: AppHandle, save: bool) -> Result<bool, String> {
    let state: State<'_, AppState> = app.state();
    let ready = rpc::prepare_close(&state.host, save, &Dialogs(&app));
    sync_title(&app);
    if !ready? {
        return Ok(false);
    }
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        window.destroy().map_err(|e| e.to_string())?;
    }
    Ok(true)
}

/// Fyll dokumentet fra `SKOLECAS_SEED` (inntastinger skilt med `;`), til utprøving.
#[cfg(debug_assertions)]
fn seed(host: &mut Host) {
    if let Ok(inputs) = std::env::var("SKOLECAS_SEED") {
        for input in inputs.split(';').filter(|i| !i.trim().is_empty()) {
            if let skolecas_api::InputResult::Error { message, .. } = host.session.eval_input(input)
            {
                eprintln!("SKOLECAS_SEED «{input}»: {message}");
            }
        }
    }
}

fn autosave_regularly(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(AUTOSAVE_EVERY);
            if let Err(e) = lock(&app.state::<AppState>().host).autosave() {
                eprintln!("Kunne ikke skrive sikkerhetskopien: {e}");
            }
        }
    });
}

pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            #[allow(unused_mut)]
            let mut host = Host::new(app.path().app_data_dir().ok());
            #[cfg(debug_assertions)]
            seed(&mut host);
            app.manage(AppState { host: Mutex::new(host), title: Mutex::default() });
            sync_title(app.handle());
            autosave_regularly(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let mut host = lock(&state.host);
                if !host.session.dirty() {
                    // Fjerner en utdatert sikkerhetskopi.
                    if let Err(e) = host.autosave() {
                        eprintln!("Kunne ikke fjerne sikkerhetskopien: {e}");
                    }
                } else if window.emit(CLOSE_REQUESTED, ()).is_ok() {
                    // Uten et grensesnitt som kan spørre, skal vinduet fortsatt kunne lukkes.
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![engine, file, close_window]);
    menu::install(builder).run(tauri::generate_context!()).expect("kunne ikke starte SkoleCAS");
}
