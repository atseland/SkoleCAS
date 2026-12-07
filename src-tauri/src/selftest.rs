//! Selvtestmodus (`SKOLECAS_SELFTEST=1`): appen starter som vanlig, men med en midlertidig
//! datamappe, og grensesnittet kjører `ui/src/selftest/` i webviewen. Resultatet sendes hit,
//! skrives til terminalen (én linje per sjekk), og appen avslutter med kode 0 eller 1.
//!
//! Kommandoene under er bare registrert i selvtestmodus; ellers svarer Tauri «command not found»,
//! og grensesnittet laster ikke selvtesten.

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

/// Hvor lenge selvtesten får kjøre før den regnes som hengt (exit-kode 2).
const TIMEOUT: Duration = Duration::from_secs(420);

/// Er selvtestmodus slått på?
pub fn enabled() -> bool {
    std::env::var_os("SKOLECAS_SELFTEST").is_some_and(|v| v == "1")
}

/// Den midlertidige datamappa, ny for hver prosess. Brukerens egen datamappe røres aldri.
pub fn data_dir() -> PathBuf {
    std::env::temp_dir().join(format!("skolecas-selftest-{}", std::process::id()))
}

/// Fjern den midlertidige datamappa.
pub fn cleanup() {
    if enabled() {
        let _ = std::fs::remove_dir_all(data_dir());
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
