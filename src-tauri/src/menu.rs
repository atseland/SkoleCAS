//! Menylinjen på macOS.
//!
//! Standardmenyens «Avslutt» avslutter prosessen uten å spørre vinduet. Her lukker valget heller
//! hovedvinduet, slik at ulagrede endringer fanges opp.

use tauri::{Builder, Wry};

#[cfg(not(target_os = "macos"))]
pub(crate) fn install(builder: Builder<Wry>) -> Builder<Wry> {
    builder
}

#[cfg(target_os = "macos")]
pub(crate) fn install(builder: Builder<Wry>) -> Builder<Wry> {
    use tauri::Manager;
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};

    const QUIT: &str = "quit";

    builder
        .menu(|app| {
            let separator = PredefinedMenuItem::separator(app)?;
            let quit = MenuItem::with_id(app, QUIT, "Avslutt SkoleCAS", true, Some("CmdOrCtrl+Q"))?;
            let application = Submenu::with_items(
                app,
                "SkoleCAS",
                true,
                &[
                    &PredefinedMenuItem::hide(app, Some("Skjul SkoleCAS"))?,
                    &PredefinedMenuItem::hide_others(app, Some("Skjul andre"))?,
                    &separator,
                    &quit,
                ],
            )?;
            // Angre og gjør om står ikke her: grensesnittet tar dem selv, for hele dokumentet.
            let edit = Submenu::with_items(
                app,
                "Rediger",
                true,
                &[
                    &PredefinedMenuItem::cut(app, Some("Klipp ut"))?,
                    &PredefinedMenuItem::copy(app, Some("Kopier"))?,
                    &PredefinedMenuItem::paste(app, Some("Lim inn"))?,
                    &PredefinedMenuItem::select_all(app, Some("Merk alt"))?,
                ],
            )?;
            let window = Submenu::with_items(
                app,
                "Vindu",
                true,
                &[
                    &PredefinedMenuItem::minimize(app, Some("Minimer"))?,
                    &PredefinedMenuItem::fullscreen(app, Some("Fullskjerm"))?,
                    &PredefinedMenuItem::close_window(app, Some("Lukk vinduet"))?,
                ],
            )?;
            Menu::with_items(app, &[&application, &edit, &window])
        })
        .on_menu_event(|app, event| {
            if event.id() == QUIT {
                match app.get_webview_window(crate::MAIN_WINDOW) {
                    Some(window) => {
                        let _ = window.close();
                    }
                    None => app.exit(0),
                }
            }
        })
}
