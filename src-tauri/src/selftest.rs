//! Selvtestmodus (`SKOLECAS_SELFTEST=1`): appen starter som vanlig, men med en midlertidig
//! datamappe, og grensesnittet kjører `ui/src/selftest/` i webviewen. Resultatet sendes hit,
//! skrives til terminalen (én linje per sjekk), og appen avslutter med kode 0 eller 1.
//!
//! Kommandoene under er bare registrert i selvtestmodus; ellers svarer Tauri «command not found»,
//! og grensesnittet laster ikke selvtesten.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

/// Hvor lenge selvtesten får kjøre før den regnes som hengt (exit-kode 2).
const TIMEOUT: Duration = Duration::from_secs(420);

/// Er selvtestmodus slått på?
pub fn enabled() -> bool {
    std::env::var_os("SKOLECAS_SELFTEST").is_some_and(|v| v == "1")
}

/// `SKOLECAS_E2E_TEMP_DATA` for e2e mot den ekte appen (`ui/e2e-app/`), bare i bygg med featuren
/// `e2e-webdriver`: `1` eller en mappe som den midlertidige datamappa lages i.
pub fn e2e_temp_data() -> Option<std::ffi::OsString> {
    if !cfg!(feature = "e2e-webdriver") {
        return None;
    }
    std::env::var_os("SKOLECAS_E2E_TEMP_DATA").filter(|v| !v.is_empty() && v != "0")
}

/// Skal appen bruke en midlertidig datamappe? Selvtestmodus gjør det, og e2e mot den ekte appen
/// (`SKOLECAS_E2E_TEMP_DATA`) uten å starte selvtesten.
pub fn temp_data() -> bool {
    enabled() || e2e_temp_data().is_some()
}

/// Skal appen ligge i bakgrunnen uten å ta fokus fra skrivebordet (`SKOLECAS_E2E_BACKGROUND=1`, bare
/// i bygg med featuren `e2e-webdriver`)? Vinduet vises fortsatt, men uten fokus.
pub fn background() -> bool {
    cfg!(feature = "e2e-webdriver")
        && std::env::var_os("SKOLECAS_E2E_BACKGROUND").is_some_and(|v| v == "1")
}

/// Svaret neste filvelger gir i stedet for å vises (`e2e_next_path`). Bare i bygg med featuren
/// `e2e-webdriver`, som aldri sendes ut: en test kan ikke styre systemets filvelger.
#[cfg(feature = "e2e-webdriver")]
static NEXT_PATH: std::sync::Mutex<Option<Option<PathBuf>>> = std::sync::Mutex::new(None);

/// Svaret neste filvelger skal gi, hvis en test har satt det: en sti, eller `None` for «Avbryt».
/// Gjelder én velger.
#[cfg(feature = "e2e-webdriver")]
pub fn next_path() -> Option<Option<PathBuf>> {
    NEXT_PATH.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take()
}

/// e2e: neste filvelger (lagre eller åpne) svarer `path` uten å vises; `null` er «Avbryt».
#[cfg(feature = "e2e-webdriver")]
#[tauri::command]
pub fn e2e_next_path(path: Option<String>) {
    *NEXT_PATH.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some(path.map(PathBuf::from));
}

/// Datamappa denne kjøringen laget, så `cleanup` aldri sletter en mappe som fantes fra før.
static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Den midlertidige datamappa: en ny, tom mappe som denne prosessen lager selv (`create_dir` feiler
/// hvis navnet finnes), så en mappe fra før gjenbrukes eller slettes aldri. Brukerens egen datamappe
/// røres aldri. Feiler det, stopper selvtesten her i stedet for å skrive et annet sted.
pub fn data_dir() -> PathBuf {
    DATA_DIR
        .get_or_init(|| {
            // e2e eier mappa selv og sletter den, også når appen avsluttes med signal (da kjører ikke
            // `cleanup`).
            let base = e2e_temp_data()
                .filter(|v| v != "1")
                .map(PathBuf::from)
                .filter(|p| p.is_dir())
                .unwrap_or_else(std::env::temp_dir);
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.subsec_nanos());
            for attempt in 0..100u32 {
                let dir = base
                    .join(format!("skolecas-selftest-{}-{nanos:09}-{attempt}", std::process::id()));
                match std::fs::create_dir(&dir) {
                    Ok(()) => return dir,
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(e) => panic!("selvtesten fikk ikke laget datamappa {}: {e}", dir.display()),
                }
            }
            panic!("selvtesten fant ikke et ledig navn for datamappa i {}", base.display())
        })
        .clone()
}

/// Fjern datamappa, men bare den denne kjøringen laget.
pub fn cleanup() {
    if let Some(dir) = DATA_DIR.get()
        && let Err(e) = std::fs::remove_dir_all(dir)
    {
        eprintln!("selvtesten fikk ikke slettet datamappa {}: {e}", dir.display());
    }
}

/// Avslutt med kode 2 hvis selvtesten henger.
pub fn watchdog(app: AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(TIMEOUT);
        println!("SELFTEST TIDSAVBRUDD etter {} s", TIMEOUT.as_secs());
        app.exit(2);
    });
}

#[derive(Serialize)]
pub struct Config {
    dir: String,
    /// Sekunder vinduet står igjen etter siste sjekk (`SKOLECAS_SELFTEST_HOLD`), til skjermbilde.
    hold: u64,
}

#[derive(Deserialize)]
pub struct Check {
    name: String,
    ok: bool,
    detail: String,
    ms: u64,
}

/// Grensesnittet spør; at svaret finnes, betyr selvtestmodus.
#[tauri::command]
pub fn selftest_config() -> Config {
    let hold =
        std::env::var("SKOLECAS_SELFTEST_HOLD").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    Config { dir: data_dir().to_string_lossy().into_owned(), hold }
}

#[tauri::command]
pub fn selftest_log(line: String) {
    println!("SELFTEST   {line}");
}

/// Skriv resultatet og avslutt: 0 når alle sjekkene gikk, ellers 1.
#[tauri::command]
pub fn selftest_report(app: AppHandle, user_agent: String, checks: Vec<Check>) {
    println!("SELFTEST start: {user_agent}");
    for c in &checks {
        println!(
            "SELFTEST {} {} {} ({} ms)",
            if c.ok { "ok  " } else { "FEIL" },
            c.name,
            c.detail,
            c.ms
        );
    }
    let failed = checks.iter().filter(|c| !c.ok).count();
    println!("SELFTEST ferdig: {} sjekker, {failed} feil", checks.len());
    app.exit(i32::from(failed > 0 || checks.is_empty()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_is_new_and_only_it_is_removed() {
        // En mappe med det gamle navnet (bare pid) fantes fra før og skal stå urørt.
        let old = std::env::temp_dir().join(format!("skolecas-selftest-{}", std::process::id()));
        std::fs::create_dir_all(&old).unwrap();
        let dir = data_dir();
        assert_ne!(dir, old);
        assert!(dir.is_dir() && std::fs::read_dir(&dir).unwrap().next().is_none(), "ny og tom");
        assert_eq!(data_dir(), dir, "samme mappe hele kjøringen");
        cleanup();
        assert!(!dir.exists());
        assert!(old.is_dir(), "en mappe kjøringen ikke laget, slettes ikke");
        std::fs::remove_dir(&old).unwrap();
    }
}
