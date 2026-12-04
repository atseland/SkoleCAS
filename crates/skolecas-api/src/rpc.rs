//! Kommandoene grensesnittet kaller, med JSON inn og ut. Tauri-appen og testserveren bruker
//! samme tolkning, så begge kjører nøyaktig samme kode.

use crate::ErrorDto;
use crate::errors::Reason;
use skolecas_expr::Message;
use skolecas_expr::msg;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::exam_policy::{FileCommand, Watched};
use crate::{CasMode, Host, ObjectPatch, ToolClick, Viewport};

/// Filvelgeren brukeren får se. Uten et valg skrives det aldri noe.
pub trait FileChooser {
    fn open_path(&self) -> Option<PathBuf>;
    fn save_path(&self, suggested: &str) -> Option<PathBuf>;
    // --- custom tools ---
    fn open_tools_path(&self) -> Option<PathBuf> {
        self.open_path()
    }
    fn save_tools_path(&self, suggested: &str) -> Option<PathBuf> {
        self.save_path(suggested)
    }
    // --- sheet ---
    fn open_csv_path(&self) -> Option<PathBuf> {
        self.open_path()
    }
    fn save_csv_path(&self, suggested: &str) -> Option<PathBuf> {
        self.save_path(suggested)
    }
}

/// Kommandoene som kan vise en filvelger og derfor må kjøres med [`call_file`].
pub const FILE_COMMANDS: [&str; 13] = [
    // --- animation export ---
    "anim_save",
    // --- custom tools ---
    "customtool_export",
    "customtool_import",
    "save",
    "open",
    // --- settings/export/exam ---
    "export_svg",
    "export_png",
    "export_markdown",
    "export_csv",
    "exam_save_log",
    // --- dynamics ---
    "export_protocol",
    // --- sheet ---
    "sheet_import_csv",
    "sheet_export_csv",
];

// --- skall --- vern mot panic, se `guard.rs`.
pub use crate::guard::{ENGINE_PANIC, call_guarded, engine_panic, guarded, lock, try_lock};
// --- /skall ---

fn arguments<T: DeserializeOwned>(args: Value) -> Result<T, Message> {
    serde_json::from_value(args).map_err(|e| msg!("rpc.arguments", reason = e.to_string()))
}

fn reply(value: impl Serialize) -> Result<Value, Message> {
    serde_json::to_value(value).map_err(Reason::reason)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Id {
    id: u64,
}

#[derive(Deserialize)]
struct Text {
    text: String,
}

#[derive(Deserialize)]
struct Update {
    id: u64,
    patch: ObjectPatch,
}

#[derive(Deserialize)]
struct Slide {
    id: u64,
    value: f64,
    gesture: Option<u64>,
}

// --- ytelse ---
#[derive(Deserialize)]
struct Release {
    gesture: Option<u64>,
}
// --- /ytelse ---

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Move {
    id: u64,
    x: f64,
    y: f64,
    units_per_px: f64,
    gesture: Option<u64>,
}

#[derive(Deserialize)]
struct Drag {
    id: u64,
    dx: f64,
    dy: f64,
    gesture: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct At {
    x: f64,
    y: f64,
    units_per_px: f64,
}

#[derive(Deserialize)]
struct View {
    view: String,
    viewport: Viewport,
}

#[derive(Deserialize)]
struct Suggest {
    id: u64,
    key: String,
}

#[derive(Deserialize)]
struct Click {
    click: ToolClick,
}

#[derive(Deserialize)]
struct Preview {
    tool: String,
    viewport: Viewport,
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
struct CasInput {
    row: usize,
    text: String,
    mode: CasMode,
}

#[derive(Deserialize)]
struct Row {
    row: usize,
}

// --- cas ---
#[derive(Deserialize)]
struct Show {
    row: usize,
    shown: bool,
}

// --- calc ---
#[derive(Deserialize)]
struct Calculate {
    text: String,
    #[serde(default)]
    answers: Vec<String>,
}

#[derive(Deserialize)]
struct Name {
    name: String,
}

#[derive(Deserialize)]
struct Accept {
    accept: bool,
}

/// Utfør en kommando uten filvelger.
pub fn call(host: &mut Host, command: &str, args: Value) -> Result<Value, ErrorDto> {
    Ok(dispatch(host, command, args)?)
}

fn dispatch(host: &mut Host, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "eval_input" => {
            let a: Text = arguments(args)?;
            reply(host.session.eval_input(&a.text))
        }
        "update_object" => {
            let a: Update = arguments(args)?;
            reply(host.session.update_object(a.id, a.patch))
        }
        "delete_object" => reply(host.session.delete_object(arguments::<Id>(args)?.id)),
        "duplicate_object" => reply(host.session.duplicate_object(arguments::<Id>(args)?.id)),
        "set_slider" => {
            let a: Slide = arguments(args)?;
            reply(host.session.set_slider(a.id, a.value, a.gesture))
        }
        "move_point" => {
            let a: Move = arguments(args)?;
            reply(host.session.move_point(a.id, a.x, a.y, a.units_per_px, a.gesture))
        }
        "drag_object" => {
            let a: Drag = arguments(args)?;
            reply(host.session.drag_object(a.id, a.dx, a.dy, a.gesture))
        }
        // --- ytelse ---
        "end_gesture" => reply(host.session.release_gesture(arguments::<Release>(args)?.gesture)),
        "refresh_pending" => reply(host.session.refresh_pending()),
        // --- /ytelse ---
        "pick" => {
            let a: At = arguments(args)?;
            reply(host.session.pick(a.x, a.y, a.units_per_px))
        }
        "objects" => reply(host.session.objects()),
        "draw_list" => {
            let a: View = arguments(args)?;
            reply(host.session.draw_list(&a.view, &a.viewport))
        }
        "suggestions" => reply(host.session.suggestions(arguments::<Id>(args)?.id)),
        "apply_suggestion" => {
            let a: Suggest = arguments(args)?;
            reply(host.session.apply_suggestion(a.id, &a.key)?)
        }
        "undo" => reply(host.session.undo()),
        "redo" => reply(host.session.redo()),
        "tool_click" => reply(host.session.tool_click(&arguments::<Click>(args)?.click)),
        "tool_value" => reply(host.session.tool_value(&arguments::<Text>(args)?.text)),
        "tool_cancel" => reply(host.session.tool_cancel()),
        "tool_preview" => {
            let a: Preview = arguments(args)?;
            reply(host.session.tool_preview(&a.tool, &a.viewport, a.x, a.y))
        }
        "cas_rows" => reply(host.session.cas_rows()),
        "cas_eval" => {
            let a: CasInput = arguments(args)?;
            reply(host.session.cas_eval(a.row, &a.text, a.mode))
        }
        "cas_delete" => reply(host.session.cas_delete(arguments::<Row>(args)?.row)),
        // --- cas ---
        "cas_show" => {
            let a: Show = arguments(args)?;
            reply(host.session.cas_show(a.row, a.shown))
        }
        // --- calc ---
        "calculate" => {
            let a: Calculate = arguments(args)?;
            reply(host.session.calculate(&a.text, &a.answers))
        }
        "document_state" => reply(host.session.document_state()),
        "set_untitled_name" => {
            host.untitled = arguments::<Name>(args)?.name;
            reply(())
        }
        "new_document" => reply(host.new_document()?),
        "recent_files" => reply(host.recent_files()),
        "recoverable" => reply(host.recoverable()),
        "recover" => reply(host.recover(arguments::<Accept>(args)?.accept)?),
        "autosave" => reply(host.autosave()?),
        // --- filer ---
        "app_notices" => reply(host.take_notices()),
        // --- skall ---
        #[cfg(debug_assertions)]
        "test_panic" => crate::guard::test_panic(host, args),
        // --- /skall ---
        // Resten hører til en modul: `handles` sier hvilke kommandoer, `rpc` utfører dem.
        // --- probability ---
        c if crate::probability::handles(c) => crate::probability::rpc(&mut host.session, c, args),
        // --- /probability ---
        // --- settings/export/exam ---
        c if crate::settings_rpc::handles(c) => crate::settings_rpc::rpc(host, c, args),
        // --- /settings/export/exam ---
        // --- animation export ---
        c if crate::animate::handles(c) => crate::animate::rpc(host, c, args),
        // --- custom tools ---
        c if crate::custom_tools::handles(c) => crate::custom_tools::rpc(host, c, args),
        // --- dynamics ---
        c if crate::trace::handles(c) => crate::trace::rpc(&mut host.session, c, args),
        c if crate::protocol::handles(c) => crate::protocol::rpc(&mut host.session, c, args),
        c if crate::perspectives::handles(c) => crate::perspectives::rpc(host, c, args),
        // --- utklipp og flyt --- før «sheet_» og «stats_», som ellers ville tatt dem.
        c if crate::clipboard::handles(c) => crate::clipboard::rpc(&mut host.session, c, args),
        c if crate::flow::handles(c) => crate::flow::rpc(&mut host.session, c, args),
        // --- sheet ---
        c if crate::sheet::handles(c) => crate::sheet::rpc(host, c, args),
        c if crate::stats::handles(c) => crate::stats::rpc(host, c, args),
        c if crate::table::handles(c) => crate::table::rpc(host, c, args),
        // --- 3d ---
        c if crate::space::handles(c) => crate::space::rpc(&mut host.session, c, args),
        // --- conic ---
        c if crate::conic::handles(c) => crate::conic::rpc(&mut host.session, c, args),
        // --- vector form ---
        c if crate::vector_form::handles(c) => crate::vector_form::rpc(&mut host.session, c, args),
        "ui_snapshot" => crate::snapshot::rpc(host, args),
        // --- a11y ---
        c if crate::a11y::handles(c) => crate::a11y::rpc(&mut host.session, c, args),
        // --- help ---
        c if crate::commands_help::handles(c) => {
            crate::commands_help::rpc(&mut host.session, c, args)
        }
        // --- /help ---
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Save {
    /// «Lagre som»: spør om filen selv om dokumentet har en.
    save_as: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Open {
    /// En fil fra listen over nylig brukte; uten den vises filvelgeren.
    path: Option<String>,
}

/// Forbered lukking etter at brukeren har tatt stilling til ulagrede endringer: med `save` lagres
/// dokumentet først, ellers forkastes sikkerhetskopien. `false` betyr at lagringen ble avbrutt og
/// at vinduet skal bli stående. Under eksamen avvises lukkingen.
pub fn prepare_close(
    host: &Mutex<Host>,
    save: bool,
    chooser: &dyn FileChooser,
) -> Result<bool, ErrorDto> {
    guarded::<_, Message>(host, Host::refuse_closing)?;
    if save {
        Ok(call_file(host, "save", json!({}), chooser)?["done"] == true)
    } else {
        guarded::<_, Message>(host, |host| {
            // En eksamen kan ha startet siden.
            host.refuse_closing()?;
            host.abandon_changes()
        })?;
        Ok(true)
    }
}

/// Utfør en filkommando. Låsen holdes ikke mens filvelgeren vises. Svaret `{"done": false}`
/// betyr at brukeren avbrøt.
pub fn call_file(
    host: &Mutex<Host>,
    command: &str,
    args: Value,
    chooser: &dyn FileChooser,
) -> Result<Value, ErrorDto> {
    // --- skall ---
    let result = crate::guard::catching(host, || {
        // Eksamensreglene for filkommandoer håndheves her, for alle sammen.
        let _running = FileCommand::begin(host, command)?;
        dispatch_file(host, command, args, &Watched { host, chooser })
    });
    Ok(result?)
    // --- /skall ---
}

fn dispatch_file(
    host: &Mutex<Host>,
    command: &str,
    args: Value,
    chooser: &dyn FileChooser,
) -> Result<Value, Message> {
    // --- settings/export/exam ---
    if let Some(result) = crate::export::call_file(host, command, args.clone(), chooser) {
        return result;
    }
    // --- /settings/export/exam ---
    // --- animation export ---
    if command == "anim_save" {
        return crate::animate::save(host, chooser);
    }
    // --- custom tools ---
    if crate::custom_tools::handles_file(command) {
        return crate::custom_tools::call_file(host, command, args, chooser);
    }
    let done = |done: bool| Ok(json!({ "done": done }));
    match command {
        "save" => {
            let a: Save = arguments(args)?;
            let (known, suggested, document) = {
                let host = lock(host);
                let known = host.session.path().map(PathBuf::from);
                (known, host.suggested_file_name(), host.document())
            };
            let path = match known.filter(|_| !a.save_as) {
                Some(path) => path,
                None => match chooser.save_path(&suggested) {
                    Some(path) => path,
                    None => return done(false),
                },
            };
            let mut host = lock(host);
            host.same_document(document)?;
            host.save_to(path)?;
            done(true)
        }
        "open" => {
            let a: Open = arguments(args)?;
            let path = match a.path {
                Some(path) => {
                    lock(host).recent_path(&path).ok_or_else(|| msg!("file.notRecent"))?
                }
                None => match chooser.open_path() {
                    Some(path) => path,
                    None => return done(false),
                },
            };
            lock(host).open(path)?;
            done(true)
        }
        // --- sheet ---
        c if crate::sheet::handles(c) => crate::sheet::call_file(host, c, args, chooser),
        other => Err(msg!("rpc.unknownFileCommand", name = other)),
    }
}

#[cfg(test)]
mod routing_tests {
    use serde_json::json;

    /// En kommando fra hver modul, og flere der et prefiks deles (utklipp og flyt står foran
    /// `sheet_` og `stats_`), når fram til en modul som kjenner den.
    #[test]
    fn every_module_gets_its_commands() {
        for command in [
            "probability_settings",
            "exam_log_seen",
            "anim_objects",
            "customtool_list",
            "trace_info",
            "protocol",
            "protocol_step",
            "perspectives",
            "sheet_clip",
            "sheet_paste_clip",
            "sheet_view",
            "delete_reporting",
            "stats_columns",
            "stats_one",
            "table_values",
            "number_fields",
            "scene3",
            "space_tool_click",
            "conic_form",
            "vector_form",
            "ui_snapshot",
            "a11y_speech",
            "help_list",
        ] {
            let mut host = crate::Host::new(None);
            if let Err(e) = super::call(&mut host, command, json!({})) {
                assert_ne!(e.code, "rpc.unknownCommand", "{command}: {e}");
            }
        }
    }
}
