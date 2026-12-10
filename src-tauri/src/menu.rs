//! Menylinjen på macOS, på det valgte språket.
//!
//! Standardmenyens «Avslutt» avslutter prosessen uten å spørre vinduet. Her lukker valget heller
//! hovedvinduet, slik at ulagrede endringer fanges opp (for «Avslutt» fra Dock, se
//! `quit_macos.rs`). Filvalgene sendes til grensesnittet, som
//! spør om ulagrede endringer før noe byttes ut.

use skolecas_api::Language;
#[cfg(any(target_os = "macos", test))]
use skolecas_api::contract::MENU_ACTIONS;
use tauri::{AppHandle, Builder, Wry};

/// Tekstene i menylinjen.
#[cfg(any(target_os = "macos", test))]
#[derive(Debug, PartialEq, Eq)]
struct Labels {
    /// «Om SkoleCAS» øverst i appmenyen.
    about: &'static str,
    quit: &'static str,
    hide: &'static str,
    hide_others: &'static str,
    file: &'static str,
    edit: &'static str,
    window: &'static str,
    /// Filvalgene grensesnittet utfører, i rekkefølgen i [`FILE`].
    files: [&'static str; 4],
    // I rekkefølgen i [`EXTRA`].
    extra: [&'static str; 3],
    /// Klipp ut, kopier, lim inn og merk alt.
    clipboard: [&'static str; 4],
    /// Minimer, fullskjerm og lukk.
    windows: [&'static str; 3],
}

/// Id-en til hvert filvalg, som grensesnittet får, og snarveien.
#[cfg(any(target_os = "macos", test))]
const FILE: [(&str, &str); 4] = [
    (MENU_ACTIONS[0], "CmdOrCtrl+N"),
    (MENU_ACTIONS[1], "CmdOrCtrl+O"),
    (MENU_ACTIONS[2], "CmdOrCtrl+S"),
    (MENU_ACTIONS[3], "CmdOrCtrl+Shift+S"),
];
#[cfg(any(target_os = "macos", test))]
const EXTRA: [(&str, &str); 3] = [
    (MENU_ACTIONS[4], "CmdOrCtrl+,"),
    (MENU_ACTIONS[5], "CmdOrCtrl+E"),
    (MENU_ACTIONS[6], "CmdOrCtrl+P"),
];
/// «Om SkoleCAS»: samme visning som valget i Arkiv-menyen i vinduet. Ingen snarvei.
#[cfg(any(target_os = "macos", test))]
const ABOUT: &str = MENU_ACTIONS[7];

/// Id-ene som sendes videre til grensesnittet.
#[cfg(any(target_os = "macos", test))]
fn forwarded() -> impl Iterator<Item = &'static str> {
    FILE.iter().chain(&EXTRA).map(|(id, _)| *id).chain([ABOUT])
}

#[cfg(any(target_os = "macos", test))]
fn labels(language: Language) -> Labels {
    let t = |nb, nn, en| language.pick(nb, nn, en);
    Labels {
        about: t("Om SkoleCAS", "Om SkoleCAS", "About SkoleCAS"),
        quit: t("Avslutt SkoleCAS", "Avslutt SkoleCAS", "Quit SkoleCAS"),
        hide: t("Skjul SkoleCAS", "Gøym SkoleCAS", "Hide SkoleCAS"),
        hide_others: t("Skjul andre", "Gøym andre", "Hide Others"),
        file: t("Arkiv", "Arkiv", "File"),
        edit: t("Rediger", "Rediger", "Edit"),
        window: t("Vindu", "Vindauge", "Window"),
        files: [
            t("Ny", "Ny", "New"),
            t("Åpne …", "Opne …", "Open …"),
            t("Lagre", "Lagre", "Save"),
            t("Lagre som …", "Lagre som …", "Save as …"),
        ],
        extra: [
            t("Innstillinger …", "Innstillingar …", "Settings …"),
            t("Eksporter …", "Eksporter …", "Export …"),
            t("Skriv ut …", "Skriv ut …", "Print …"),
        ],
        clipboard: [
            t("Klipp ut", "Klipp ut", "Cut"),
            t("Kopier", "Kopier", "Copy"),
            t("Lim inn", "Lim inn", "Paste"),
            t("Merk alt", "Merk alt", "Select All"),
        ],
        windows: [
            t("Minimer", "Minimer", "Minimize"),
            t("Fullskjerm", "Fullskjerm", "Full Screen"),
            t("Lukk vinduet", "Lukk vindauget", "Close Window"),
        ],
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn install(builder: Builder<Wry>) -> Builder<Wry> {
    builder
}

/// Uten en menylinje er det ingenting å bytte språk på.
#[cfg(not(target_os = "macos"))]
pub(crate) fn follow(_: &AppHandle, _: Language) {}

#[cfg(target_os = "macos")]
const QUIT: &str = "quit";

#[cfg(target_os = "macos")]
fn build(app: &AppHandle, language: Language) -> tauri::Result<tauri::menu::Menu<Wry>> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};

    let text = labels(language);
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, QUIT, text.quit, true, Some("CmdOrCtrl+Q"))?;
    // Ikke `PredefinedMenuItem::about`: det viser systemets eget panel, ikke visningen med NOTICE.
    let about = MenuItem::with_id(app, ABOUT, text.about, true, None::<&str>)?;
    let application = Submenu::with_items(
        app,
        "SkoleCAS",
        true,
        &[
            &about,
            &separator,
            &PredefinedMenuItem::hide(app, Some(text.hide))?,
            &PredefinedMenuItem::hide_others(app, Some(text.hide_others))?,
            &separator,
            &quit,
        ],
    )?;
    let item =
        |(id, key): (&str, &str), label: &str| MenuItem::with_id(app, id, label, true, Some(key));
    let [new, open, save, save_as] = std::array::from_fn(|i| item(FILE[i], text.files[i]));
    let [settings, export, print] = std::array::from_fn(|i| item(EXTRA[i], text.extra[i]));
    let file = Submenu::with_items(
        app,
        text.file,
        true,
        // Samme grupper som Arkiv-menyen i vinduet.
        &[&new?, &open?, &save?, &save_as?, &separator, &export?, &print?, &separator, &settings?],
    )?;
    // Angre og gjør om står ikke her: grensesnittet tar dem selv, for hele dokumentet.
    let [cut, copy, paste, select_all] = text.clipboard.map(Some);
    let edit = Submenu::with_items(
        app,
        text.edit,
        true,
        &[
            &PredefinedMenuItem::cut(app, cut)?,
            &PredefinedMenuItem::copy(app, copy)?,
            &PredefinedMenuItem::paste(app, paste)?,
            &PredefinedMenuItem::select_all(app, select_all)?,
        ],
    )?;
    let [minimize, fullscreen, close] = text.windows.map(Some);
    let window = Submenu::with_items(
        app,
        text.window,
        true,
        &[
            &PredefinedMenuItem::minimize(app, minimize)?,
            &PredefinedMenuItem::fullscreen(app, fullscreen)?,
            &PredefinedMenuItem::close_window(app, close)?,
        ],
    )?;
    Menu::with_items(app, &[&application, &file, &edit, &window])
}

#[cfg(target_os = "macos")]
pub(crate) fn install(builder: Builder<Wry>) -> Builder<Wry> {
    use tauri::{Emitter, Manager};

    /// Hendelsen grensesnittet lytter på; innholdet er id-en til menyvalget.
    const MENU: &str = "menu";

    builder.menu(|app| build(app, Language::default())).on_menu_event(|app, event| {
        if let Some(id) = forwarded().find(|id| event.id() == *id) {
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

/// Bytt menylinjen til språket. Menyen lages på hovedtråden, og den som spør venter ikke.
#[cfg(target_os = "macos")]
pub(crate) fn follow(app: &AppHandle, language: Language) {
    let handle = app.clone();
    let swap = move || {
        if let Err(e) = build(&handle, language).and_then(|menu| handle.set_menu(menu).map(drop)) {
            eprintln!("Kunne ikke bytte språk i menyen: {e}");
        }
    };
    if let Err(e) = app.run_on_main_thread(swap) {
        eprintln!("Kunne ikke bytte språk i menyen: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_has_every_label_in_the_chosen_language() {
        for language in Language::ALL {
            let l = labels(language);
            let all = [l.about, l.quit, l.hide, l.hide_others, l.file, l.edit, l.window];
            let rest = l.files.iter().chain(&l.extra).chain(&l.clipboard).chain(&l.windows);
            assert!(all.iter().chain(rest).all(|t| !t.is_empty()), "{language:?}");
        }
        assert_eq!(labels(Language::Nb).files[1], "Åpne …");
        assert_eq!(labels(Language::Nn).files[1], "Opne …");
        assert_eq!(labels(Language::En).file, "File");
        // Id-ene grensesnittet lytter etter.
        assert_eq!(FILE.map(|(id, _)| id), ["new", "open", "save", "saveAs"]);
        assert_eq!(EXTRA.map(|(id, _)| id), ["settings", "export", "print"]);
        assert_eq!(labels(Language::Nb).about, "Om SkoleCAS");
        assert_eq!(labels(Language::En).about, "About SkoleCAS");
    }

    #[test]
    fn every_menu_action_reaches_the_interface() {
        // Alt grensesnittet kan utføre, sendes videre, også «Om SkoleCAS».
        assert_eq!(forwarded().collect::<Vec<_>>(), MENU_ACTIONS);
        assert_eq!(ABOUT, "about");
    }
}
