//! Vinduet under eksamensmodus: fullskjerm, øverst, uten minimering, og loggføring av tapt fokus
//! og forsøk på å lukke eller minimere. Selve reglene ligger i [`skolecas_api::Host`].
//!
//! Låsen på verten holdes aldri mens vinduet endres: endringene kan selv gi vindushendelser.

use skolecas_api::ExamEventKind;
use skolecas_api::rpc::lock;
use tauri::{AppHandle, Manager, Window, WindowEvent};

use crate::{AppState, MAIN_WINDOW};

fn active(app: &AppHandle) -> bool {
    lock(&app.state::<AppState>().host).exam_active()
}

fn report(app: &AppHandle, kind: ExamEventKind) {
    lock(&app.state::<AppState>().host).exam_event(kind);
}

/// Lås eller frigjør vinduet. Går en av endringene galt, loggføres hendelsene likevel.
pub(crate) fn apply(app: &AppHandle, active: bool) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.set_fullscreen(active);
        let _ = window.set_always_on_top(active);
        let _ = window.set_minimizable(!active);
    }
}

/// Etter en kommando: tilpass vinduet når eksamensmodus starter eller slutter.
pub(crate) fn after_command(app: &AppHandle, command: &str) {
    if matches!(command, "exam_start" | "exam_end") {
        apply(app, active(app));
    }
}

/// Ta opp igjen låsen når appen startes mens en eksamen pågår.
pub(crate) fn resume(app: &AppHandle) {
    if active(app) {
        apply(app, true);
    }
}

/// En filvelger skal ikke havne bak vinduet. `open` er `true` mens den er framme.
pub(crate) fn dialog(app: &AppHandle, open: bool) {
    if active(app)
        && let Some(window) = app.get_webview_window(MAIN_WINDOW)
    {
        let _ = window.set_always_on_top(!open);
    }
}

/// Hendelser i vinduet. `true` når hendelsen er ferdig behandlet her.
pub(crate) fn window_event(window: &Window, event: &WindowEvent) -> bool {
    let app = window.app_handle();
    if !active(app) {
        return false;
    }
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            report(app, ExamEventKind::CloseAttempt);
        }
        WindowEvent::Focused(false) => report(app, ExamEventKind::FocusLost),
        WindowEvent::Focused(true) => {
            report(app, ExamEventKind::FocusGained);
            if window.is_fullscreen().is_ok_and(|full| !full) {
                let _ = window.set_fullscreen(true);
            }
        }
        WindowEvent::Resized(_) if window.is_minimized().is_ok_and(|m| m) => {
            report(app, ExamEventKind::MinimizeAttempt);
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
        _ => {}
    }
    true
}
