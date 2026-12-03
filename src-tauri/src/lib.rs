//! Tauri-skallet: tynne kommandoer rundt [`skolecas_api::Session`].

use std::sync::{Mutex, MutexGuard, PoisonError};

use skolecas_api::{DrawList, InputResult, ObjectDto, Session, Viewport};
use tauri::State;

#[derive(Default)]
struct AppState(Mutex<Session>);

impl AppState {
    fn session(&self) -> MutexGuard<'_, Session> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[tauri::command]
fn eval_input(state: State<'_, AppState>, text: String) -> InputResult {
    state.session().eval_input(&text)
}

#[tauri::command]
fn objects(state: State<'_, AppState>) -> Vec<ObjectDto> {
    state.session().objects()
}

#[tauri::command]
fn draw_list(state: State<'_, AppState>, view: String, viewport: Viewport) -> DrawList {
    state.session().draw_list(&view, &viewport)
}

pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![eval_input, objects, draw_list])
        .run(tauri::generate_context!())
        .expect("kunne ikke starte SkoleCAS");
}
