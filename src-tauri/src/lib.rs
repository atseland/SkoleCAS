//! Tauri-skallet: tynne kommandoer rundt [`skolecas_api::Session`].

use std::sync::{Mutex, MutexGuard, PoisonError};

use skolecas_api::{
    CasMode, CasResult, CasRowDto, DocumentState, DrawList, InputResult, ObjectDto, ObjectPatch,
    Session, SuggestionDto, ToolClick, Viewport,
};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

mod menu;

const MAIN_WINDOW: &str = "main";
/// Hendelsen som ber grensesnittet spørre om ulagrede endringer.
const CLOSE_REQUESTED: &str = "close-requested";

struct AppState {
    session: Mutex<Session>,
    /// Navnet på et dokument som aldri er lagret, på brukerens språk.
    untitled: Mutex<String>,
}

impl Default for AppState {
    fn default() -> Self {
        AppState { session: Mutex::default(), untitled: Mutex::new("Uten navn".to_owned()) }
    }
}

impl AppState {
    fn session(&self) -> MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn untitled(&self) -> MutexGuard<'_, String> {
        self.untitled.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn title(&self) -> String {
        let document = self.session().document_state();
        let name = document.name.unwrap_or_else(|| self.untitled().clone());
        let mark = if document.dirty { " •" } else { "" };
        format!("{name}{mark} – SkoleCAS")
    }
}

fn sync_title(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        // En tittel som ikke lar seg sette, er ikke verdt å avbryte for.
        let _ = window.set_title(&app.state::<AppState>().title());
    }
}

/// Utfør en endring og hold vindustittelen oppdatert.
fn change<T>(app: &AppHandle, edit: impl FnOnce(&mut Session) -> T) -> T {
    let result = edit(&mut app.state::<AppState>().session());
    sync_title(app);
    result
}

#[tauri::command]
fn eval_input(app: AppHandle, text: String) -> InputResult {
    change(&app, |s| s.eval_input(&text))
}

#[tauri::command]
fn update_object(app: AppHandle, id: u64, patch: ObjectPatch) -> InputResult {
    change(&app, |s| s.update_object(id, patch))
}

#[tauri::command]
fn delete_object(app: AppHandle, id: u64) -> bool {
    change(&app, |s| s.delete_object(id))
}

#[tauri::command]
fn duplicate_object(app: AppHandle, id: u64) -> InputResult {
    change(&app, |s| s.duplicate_object(id))
}

#[tauri::command]
fn set_slider(app: AppHandle, id: u64, value: f64, gesture: Option<u64>) -> bool {
    change(&app, |s| s.set_slider(id, value, gesture))
}

#[tauri::command]
fn move_point(
    app: AppHandle,
    id: u64,
    x: f64,
    y: f64,
    units_per_px: f64,
    gesture: Option<u64>,
) -> bool {
    change(&app, |s| s.move_point(id, x, y, units_per_px, gesture))
}

#[tauri::command]
fn objects(state: State<'_, AppState>) -> Vec<ObjectDto> {
    state.session().objects()
}

#[tauri::command]
fn draw_list(state: State<'_, AppState>, view: String, viewport: Viewport) -> DrawList {
    state.session().draw_list(&view, &viewport)
}

#[tauri::command]
fn suggestions(state: State<'_, AppState>, id: u64) -> Vec<SuggestionDto> {
    state.session().suggestions(id)
}

#[tauri::command]
fn undo(app: AppHandle) -> bool {
    change(&app, Session::undo)
}

#[tauri::command]
fn redo(app: AppHandle) -> bool {
    change(&app, Session::redo)
}

#[tauri::command]
fn tool_click(app: AppHandle, click: ToolClick) {
    change(&app, |s| s.tool_click(&click));
}

#[tauri::command]
fn cas_rows(state: State<'_, AppState>) -> Vec<CasRowDto> {
    state.session().cas_rows()
}

#[tauri::command]
fn cas_eval(app: AppHandle, row: usize, text: String, mode: CasMode) -> CasResult {
    change(&app, |s| s.cas_eval(row, &text, mode))
}

#[tauri::command]
fn cas_delete(app: AppHandle, row: usize) -> bool {
    change(&app, |s| s.cas_delete(row))
}

#[tauri::command]
fn calculate(state: State<'_, AppState>, text: String) -> CasResult {
    state.session().calculate(&text)
}

#[tauri::command]
fn document_state(state: State<'_, AppState>) -> DocumentState {
    state.session().document_state()
}

#[tauri::command]
fn set_untitled_name(app: AppHandle, name: String) {
    *app.state::<AppState>().untitled() = name;
    sync_title(&app);
}

#[tauri::command]
fn save_document(app: AppHandle) -> Result<(), String> {
    change(&app, |s| s.save(None))
}

/// Lukk vinduet etter at brukeren har tatt stilling til ulagrede endringer. Med `save` lagres
/// dokumentet først, og vinduet blir stående hvis det ikke går.
#[tauri::command]
fn close_window(app: AppHandle, save: bool) -> Result<(), String> {
    if save {
        change(&app, |s| s.save(None))?;
    }
    match app.get_webview_window(MAIN_WINDOW) {
        Some(window) => window.destroy().map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

/// Fyll dokumentet fra `SKOLECAS_SEED` (inntastinger skilt med `;`), til utprøving.
#[cfg(debug_assertions)]
fn seed(session: &mut Session) {
    if let Ok(inputs) = std::env::var("SKOLECAS_SEED") {
        for input in inputs.split(';').filter(|i| !i.trim().is_empty()) {
            if let InputResult::Error { message, .. } = session.eval_input(input) {
                eprintln!("SKOLECAS_SEED «{input}»: {message}");
            }
        }
    }
}

pub fn run() {
    let builder = tauri::Builder::default()
        .manage(AppState::default())
        .setup(|app| {
            #[cfg(debug_assertions)]
            seed(&mut app.state::<AppState>().session());
            sync_title(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.state::<AppState>().session().document_state().dirty
                // Uten et grensesnitt som kan spørre, skal vinduet fortsatt kunne lukkes.
                && window.emit(CLOSE_REQUESTED, ()).is_ok()
            {
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            eval_input,
            update_object,
            delete_object,
            duplicate_object,
            set_slider,
            move_point,
            objects,
            draw_list,
            suggestions,
            undo,
            redo,
            tool_click,
            cas_rows,
            cas_eval,
            cas_delete,
            calculate,
            document_state,
            set_untitled_name,
            save_document,
            close_window,
        ]);
    menu::install(builder).run(tauri::generate_context!()).expect("kunne ikke starte SkoleCAS");
}
