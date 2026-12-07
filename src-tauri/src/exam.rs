//! Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07). Koden beholdes for et senere spor med SEB. Ikke slett, ikke slå på uten brukerens beslutning.
//! Flagget er `contract::EXAM_MODE_ENABLED`.
//!
//! Vinduet under eksamensmodus: fullskjerm, øverst, uten minimering, og loggføring av tapt fokus
//! og forsøk på å lukke eller minimere. Reglene står i [`skolecas_api::exam_policy`]; her gjøres de
//! bare mot vinduet.
//!
//! Ingenting her venter på verten: eksamensflagget leses fra [`AppState`], og hendelsene legges i
//! motorens kø.

use std::sync::atomic::Ordering;

use skolecas_api::exam_policy::window::{self as rules, Action, ShownDialog, Signal};
use tauri::{AppHandle, Manager, Window, WindowEvent};

use crate::{AppState, MAIN_WINDOW};

/// Lås eller frigjør vinduet. Går en av endringene galt, loggføres hendelsene likevel.
pub(crate) fn apply(app: &AppHandle, active: bool) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.set_fullscreen(active);
        let _ = window.set_always_on_top(active);
        let _ = window.set_minimizable(!active);
    }
}

/// Motoren melder hvordan det står: tilpass vinduet når eksamensmodus starter eller slutter.
pub(crate) fn mirror(app: &AppHandle, active: bool) {
    if app.state::<AppState>().exam.swap(active, Ordering::SeqCst) != active {
        apply(app, active);
    }
}

/// En filvelger skal ikke havne bak vinduet. Gjelder så lenge det som returneres, lever.
pub(crate) fn dialog(app: &AppHandle) -> ShownDialog<'_, impl Fn(u32)> {
    let state = app.state::<AppState>().inner();
    state.dialogs.show(move |dialogs| {
        let exam = app.state::<AppState>().exam.load(Ordering::SeqCst);
        if exam && let Some(window) = app.get_webview_window(MAIN_WINDOW) {
            let _ = window.set_always_on_top(rules::on_top(exam, dialogs));
        }
    })
}

fn signal(window: &Window, event: &WindowEvent) -> Signal {
    match event {
        WindowEvent::CloseRequested { .. } => Signal::CloseRequested,
        WindowEvent::Focused(focused) => Signal::Focused(*focused),
        WindowEvent::Resized(_) => {
            Signal::Resized { minimized: window.is_minimized().is_ok_and(|m| m) }
        }
        _ => Signal::Other,
    }
}

/// Hendelser i vinduet. `true` når hendelsen er ferdig behandlet her.
pub(crate) fn window_event(window: &Window, event: &WindowEvent) -> bool {
    let state = window.app_handle().state::<AppState>();
    if !state.exam.load(Ordering::SeqCst) {
        return false;
    }
    for action in rules::during_exam(signal(window, event)) {
        match *action {
            Action::PreventClose => {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                }
            }
            Action::Report(kind) => state.report(kind),
            Action::RestoreFullscreen => {
                if window.is_fullscreen().is_ok_and(|full| !full) {
                    let _ = window.set_fullscreen(true);
                }
            }
            Action::Unminimize => {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }
    }
    true
}
