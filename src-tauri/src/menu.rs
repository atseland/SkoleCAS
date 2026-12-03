//! Menylinjen på macOS.
//!
//! Standardmenyens «Avslutt» avslutter prosessen uten å spørre vinduet. Her lukker valget heller
//! hovedvinduet, slik at ulagrede endringer fanges opp (for «Avslutt» fra Dock, se
//! `quit_macos.rs`). Filvalgene sendes til grensesnittet, som
//! spør om ulagrede endringer før noe byttes ut.

use tauri::{Builder, Wry};

#[cfg(not(target_os = "macos"))]
pub(crate) fn install(builder: Builder<Wry>) -> Builder<Wry> {
    builder
}

#[cfg(target_os = "macos")]
pub(crate) fn install(builder: Builder<Wry>) -> Builder<Wry> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
    use tauri::{Emitter, Manager};

    const QUIT: &str = "quit";
    /// Hendelsen grensesnittet lytter på; innholdet er id-en til menyvalget.
    const MENU: &str = "menu";
    // --- settings/export/exam ---
    const EXTRA: [(&str, &str, &str); 3] = [
        ("settings", "Innstillinger …", "CmdOrCtrl+,"),
        ("export", "Eksporter …", "CmdOrCtrl+E"),
        ("print", "Skriv ut …", "CmdOrCtrl+P"),
    ];
    // --- /settings/export/exam ---
    const FILE: [(&str, &str, &str); 4] = [
        ("new", "Ny", "CmdOrCtrl+N"),
        ("open", "Åpne …", "CmdOrCtrl+O"),
        ("save", "Lagre", "CmdOrCtrl+S"),
        ("saveAs", "Lagre som …", "CmdOrCtrl+Shift+S"),
    ];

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
            let [new, open, save, save_as] =
                FILE.map(|(id, label, key)| MenuItem::with_id(app, id, label, true, Some(key)));
            let [settings, export, print] =
                EXTRA.map(|(id, label, key)| MenuItem::with_id(app, id, label, true, Some(key)));
            let file = Submenu::with_items(
                app,
                "Arkiv",
                true,
                // --- layout-ux --- Samme grupper som Arkiv-menyen i vinduet.
                &[
                    &new?, &open?, &save?, &save_as?, &separator, &export?, &print?, &separator,
                    &settings?,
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
            Menu::with_items(app, &[&application, &file, &edit, &window])
        })
        .on_menu_event(|app, event| {
            if let Some((id, ..)) = FILE.iter().chain(&EXTRA).find(|(id, ..)| event.id() == *id) {
                // Uten et grensesnitt er det ingenting å gjøre.
                let _ = app.emit(MENU, id);
            } else if event.id() == QUIT {
                match app.get_webview_window(crate::MAIN_WINDOW) {
                    Some(window) => {
                        let _ = window.close();
                    }
                    None => app.exit(0),
                }
            }
        })
}
