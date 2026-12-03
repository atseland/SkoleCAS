//! Tauri-skallet: tynne kommandoer rundt [`skolecas_api::rpc`], filvelgere, vindustittel og
//! automatisk sikkerhetskopi.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, PoisonError, TryLockError};
use std::time::Duration;

use serde_json::Value;
use skolecas_api::Host;
use skolecas_api::rpc::{self, FileChooser, lock};
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_dialog::DialogExt;

// --- settings/export/exam ---
mod exam;
// --- /settings/export/exam ---
// --- ytelse ---
mod coalesce;
// --- /ytelse ---
mod menu;

const MAIN_WINDOW: &str = "main";
/// Hendelsen som ber grensesnittet spørre om ulagrede endringer.
const CLOSE_REQUESTED: &str = "close-requested";
/// Hvor ofte ulagrede endringer kopieres til side.
const AUTOSAVE_EVERY: Duration = Duration::from_secs(10);

struct AppState {
    host: Mutex<Host>,
    /// Køen til motortråden. Se [`engine`].
    jobs: Mutex<Sender<Job>>,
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
// --- custom tools ---
const TOOL_FILTER: (&str, &[&str]) = ("SkoleCAS-verktøy", &["skverktøy"]);
// --- sheet ---
const CSV_FILTER: (&str, &[&str]) = ("CSV", &["csv", "tsv", "txt"]);

/// Filtypen i lagredialogen, etter endelsen på det foreslåtte navnet.
fn filter(suggested: &str) -> (&'static str, &'static [&'static str]) {
    match std::path::Path::new(suggested).extension().and_then(|e| e.to_str()) {
        Some("svg") => ("SVG", &["svg"]),
        Some("png") => ("PNG", &["png"]),
        Some("md") => ("Markdown", &["md"]),
        Some("csv") => ("CSV", &["csv"]),
        Some("txt") => ("Tekst", &["txt"]),
        // --- animation export ---
        Some("gif") => ("GIF", &["gif"]),
        Some("zip") => ("Zip", &["zip"]),
        // --- custom tools ---
        Some("skverktøy") => TOOL_FILTER,
        _ => FILTER,
    }
}

impl FileChooser for Dialogs<'_> {
    fn open_path(&self) -> Option<PathBuf> {
        self.0.dialog().file().add_filter(FILTER.0, FILTER.1).blocking_pick_file()?.into_path().ok()
    }

    fn save_path(&self, suggested: &str) -> Option<PathBuf> {
        let (name, extensions) = filter(suggested);
        self.0
            .dialog()
            .file()
            .add_filter(name, extensions)
            .set_file_name(suggested)
            .blocking_save_file()?
            .into_path()
            .ok()
    }

    // --- custom tools ---
    fn open_tools_path(&self) -> Option<PathBuf> {
        let dialog = self.0.dialog().file().add_filter(TOOL_FILTER.0, TOOL_FILTER.1);
        dialog.blocking_pick_file()?.into_path().ok()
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

/// Én motorkommando i kø, med kanalene svaret skal sendes på.
type Job = coalesce::Job<Channel<EngineReply>>;

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct EngineReply {
    ok: Option<Value>,
    error: Option<String>,
}

/// Kommandoer uten filvelger. Synkrone Tauri-kommandoer kjøres på hovedtråden i den rekkefølgen
/// de kommer, så her legges de bare i kø (det tar ingen tid). Én egen motortråd tar dem i samme
/// rekkefølge og svarer på `reply`. Slik låser en tung CAS-utregning (opptil ~4 s) aldri vinduet.
#[tauri::command]
fn engine(app: AppHandle, command: String, args: Value, reply: Channel<EngineReply>) {
    let state = app.state::<AppState>();
    let sent = lock_plain(&state.jobs).send(Job { command, args, replies: vec![reply.clone()] });
    if sent.is_err() {
        let _ = reply.send(EngineReply { ok: None, error: Some("motoren er stoppet".to_owned()) });
    }
}

/// Feil i grensesnittet (se `ui/src/crash.ts`), skrevet til stderr.
#[tauri::command]
fn log_frontend_error(text: String) {
    eprintln!("[grensesnitt] {text}");
}

/// Motortråden: kjører kommandoene én og én, i køens rekkefølge. Bevegelser som er blitt
/// overflødige mens de ventet, slås sammen (se [`coalesce`]).
fn start_engine(app: AppHandle) -> Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    std::thread::Builder::new()
        .name("skolecas-motor".to_owned())
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let mut queue = VecDeque::new();
            loop {
                if queue.is_empty() {
                    let Ok(job) = rx.recv() else { break };
                    queue.push_back(job);
                }
                queue.extend(rx.try_iter());
                let Some(job) = coalesce::next(&mut queue) else { continue };
                #[cfg(debug_assertions)]
                if std::env::var_os("SKOLECAS_TRACE").is_some() {
                    eprintln!("[motor] {}", job.command);
                }
                let result =
                    rpc::call(&mut lock(&app.state::<AppState>().host), &job.command, job.args);
                exam::after_command(&app, &job.command);
                sync_title(&app);
                let reply = match result {
                    Ok(v) => EngineReply { ok: Some(v), error: None },
                    Err(e) => EngineReply { ok: None, error: Some(e) },
                };
                // Svaret kan være stort; det kopieres bare når flere venter på det.
                let mut replies = job.replies;
                let last = replies.pop();
                let failed = |e| eprintln!("Kunne ikke sende svar på «{}»: {e}", job.command);
                for waiting in replies {
                    waiting.send(reply.clone()).unwrap_or_else(failed);
                }
                if let Some(waiting) = last {
                    waiting.send(reply).unwrap_or_else(failed);
                }
            }
        })
        .expect("kunne ikke starte motortråden");
    tx
}

fn lock_plain<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Kommandoer som kan vise en filvelger.
#[tauri::command]
async fn file(app: AppHandle, command: String, args: Value) -> Result<Value, String> {
    let state: State<'_, AppState> = app.state();
    exam::dialog(&app, true);
    let result = rpc::call_file(&state.host, &command, args, &Dialogs(&app));
    exam::dialog(&app, false);
    sync_title(&app);
    result
}

// --- settings/export/exam ---
/// Systemets utskriftsdialog for innholdet i vinduet.
#[tauri::command]
fn print_page(window: tauri::WebviewWindow) -> Result<(), String> {
    window.print().map_err(|e| e.to_string())
}

/// Skaler hele grensesnittet.
#[tauri::command]
fn set_zoom(window: tauri::WebviewWindow, factor: f64) -> Result<(), String> {
    if !(0.5..=2.5).contains(&factor) {
        return Err("ugyldig skalering".to_owned());
    }
    window.set_zoom(factor).map_err(|e| e.to_string())
}
// --- /settings/export/exam ---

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
            let jobs = Mutex::new(start_engine(app.handle().clone()));
            app.manage(AppState { host: Mutex::new(host), jobs, title: Mutex::default() });
            sync_title(app.handle());
            exam::resume(app.handle());
            // Feilsøking: `SKOLECAS_DEVTOOLS=1` åpner Web Inspector i debug-bygg.
            #[cfg(debug_assertions)]
            if std::env::var_os("SKOLECAS_DEVTOOLS").is_some()
                && let Some(window) = app.get_webview_window(MAIN_WINDOW)
            {
                window.open_devtools();
            }
            autosave_regularly(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Under eksamen kan vinduet ikke lukkes, og forsøket loggføres.
            if exam::window_event(window, event) {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                // Hovedtråden skal ikke vente på en lang utregning: er motoren opptatt,
                // spør grensesnittet som om dokumentet har ulagrede endringer.
                let mut host = match state.host.try_lock() {
                    Ok(host) => Some(host),
                    Err(TryLockError::Poisoned(p)) => Some(p.into_inner()),
                    Err(TryLockError::WouldBlock) => None,
                };
                if let Some(host) = host.as_mut().filter(|h| !h.session.dirty()) {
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
        .invoke_handler(tauri::generate_handler![
            engine,
            log_frontend_error,
            file,
            close_window,
            print_page,
            set_zoom
        ]);
    menu::install(builder).run(tauri::generate_context!()).expect("kunne ikke starte SkoleCAS");
}
