//! Kommandoene grensesnittet kaller, med JSON inn og ut. Tauri-appen og testserveren bruker
//! samme tolkning, så begge kjører nøyaktig samme kode.

use crate::ErrorDto;
use crate::{GraphicsFrame, SweepPhase};
use skolecas_expr::Message;
use skolecas_expr::msg;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::exam_policy::{FileCommand, Watched};
use crate::wire::{arguments, reply};
use crate::{CasMode, Host, ObjectPatch, SurfaceKind, ToolClick, Viewport};

/// Filvelgeren brukeren får se. Uten et valg skrives det aldri noe.
pub trait FileChooser {
    fn open_path(&self) -> Option<PathBuf>;
    fn save_path(&self, suggested: &str) -> Option<PathBuf>;
    fn open_tools_path(&self) -> Option<PathBuf> {
        self.open_path()
    }
    fn save_tools_path(&self, suggested: &str) -> Option<PathBuf> {
        self.save_path(suggested)
    }
    fn open_csv_path(&self) -> Option<PathBuf> {
        self.open_path()
    }
    fn save_csv_path(&self, suggested: &str) -> Option<PathBuf> {
        self.save_path(suggested)
    }
    /// En fil til Python-delappen: et program eller en datafil.
    fn open_python_path(&self) -> Option<PathBuf> {
        self.open_path()
    }
    fn save_python_path(&self, suggested: &str) -> Option<PathBuf> {
        self.save_path(suggested)
    }
    /// Det webviewen viser, skrevet ut som PDF (besvarelsen, `export_pdf`). Bare skallet kan det.
    fn print_pdf(&self) -> Result<Vec<u8>, Message> {
        Err(msg!("export.pdfUnavailable"))
    }
}

pub use crate::files::FILE_COMMANDS;

// Vern mot panic, se `guard.rs`.
pub use crate::guard::{ENGINE_PANIC, call_guarded, engine_panic, guarded, lock, try_lock};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Id {
    id: u64,
}

/// Flaten kommandoene skal virke på.
#[derive(Deserialize)]
struct Surface {
    surface: SurfaceKind,
}

#[derive(Deserialize)]
struct Text {
    text: String,
}

/// En inntasting; `create_sliders` er valget knappen i feilen «ikke definert» gjør.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Typed {
    text: String,
    #[serde(default)]
    create_sliders: bool,
}

#[derive(Deserialize)]
struct Update {
    ids: Vec<u64>,
    patch: ObjectPatch,
}

#[derive(Deserialize)]
struct Slide {
    id: u64,
    value: f64,
    gesture: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DragKnob {
    id: u64,
    offset_px: f64,
    gesture: u64,
}

#[derive(Deserialize)]
struct Sweep {
    id: u64,
    from: Option<SweepPhase>,
    frames: Vec<f64>,
    gesture: u64,
}

#[derive(Deserialize)]
struct Release {
    gesture: Option<u64>,
}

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

/// «Sjekk i stedet»: raden og teksten eleven så på knappen.
#[derive(Deserialize)]
struct Check {
    row: usize,
    input: String,
}

/// ●/○ i besvarelsen: raden, teksten eleven så, og om raden skal være med.
#[derive(Deserialize)]
struct Include {
    row: usize,
    input: String,
    included: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Show {
    row: usize,
    shown: bool,
    #[serde(default)]
    create_sliders: bool,
}

#[derive(Deserialize)]
struct Interpret {
    row: usize,
    /// `None` fjerner valget.
    #[serde(default)]
    choice: Option<skolecas_doc::Interpretation>,
}

fn sliders(create: bool) -> skolecas_geo::Sliders {
    if create { skolecas_geo::Sliders::Create } else { skolecas_geo::Sliders::Reject }
}

#[derive(Deserialize)]
struct Accept {
    accept: bool,
}

/// Utfør en kommando uten filvelger.
///
/// Grensesnittet kan legge `surface` («plane» eller «space») til argumentene: kommandoen virker da
/// på den flaten, uansett hvilken som er valgt, og valget er uendret etterpå. Flaten settes når
/// brukeren handler, så et kall som ligger i en kø mens fanen byttes, havner likevel på riktig
/// flate. Uten `surface` virker kommandoen på den valgte flaten (testene og harnessen).
/// `set_surface` har selv et argument som heter `surface`, og er ikke bundet av dette.
pub fn call(host: &mut Host, command: &str, mut args: Value) -> Result<Value, ErrorDto> {
    check_task(host, command, &mut args)?;
    let surface = take_surface(command, &mut args)?;
    Ok(match surface {
        Some(kind) if is_surface_bound(command) => {
            on_surface(host, kind, |host| owning_rows(host, command, args))
        }
        _ => owning_rows(host, command, args),
    }?)
}

/// Tar `task` ut av argumentene, så kommandoene ikke ser det, og avviser kallet når det ble sendt
/// fra en annen oppgave enn den som er valgt nå, også en fra et dokument som er byttet ut: et kall
/// som var underveis da oppgaven eller dokumentet ble byttet, skal ikke treffe den nye (id-er for
/// objekter og rader kan være like i to oppgaver). Uten `task` gjelder kallet den valgte. Kommandoene som velger oppgave eller gjelder
/// hele dokumentet, og øyeblikksbildet som henter den valgte, sjekkes ikke.
fn check_task(host: &Host, command: &str, args: &mut Value) -> Result<(), Message> {
    let Some(found) = args.as_object_mut().and_then(|all| all.remove("task")) else {
        return Ok(());
    };
    let id = arguments::<u64>(found)?;
    // Eksamen og appvalgene gjelder hele appen; en eksamenshendelse (f.eks. at vinduet ble forlatt)
    // skal loggføres selv om den kommer midt i et bytte.
    // Besvarelsen (topptekst, vedlegg og PDF) gjelder hele dokumentet, men bare det som er åpent:
    // et kall fra alle oppgavene i det godtas, et fra et dokument som er byttet ut, ikke.
    if crate::delivery::handles(command) || command == "export_pdf" {
        return if host.is_task_of_document(id) { Ok(()) } else { Err(msg!("task.notActive")) };
    }
    let whole_document = crate::tasks::handles(command)
        || command.starts_with("exam_")
        || [
            "ui_snapshot",
            "new_document",
            "recover",
            "save",
            "open",
            "app_settings",
            "set_app_settings",
        ]
        .contains(&command);
    if !whole_document && host.is_other_task(id) {
        return Err(msg!("task.notActive"));
    }
    Ok(())
}

/// Tar `surface` ut av argumentene, så kommandoene ikke ser det.
fn take_surface(command: &str, args: &mut Value) -> Result<Option<SurfaceKind>, Message> {
    if command == "set_surface" {
        return Ok(None);
    }
    let Some(found) = args.as_object_mut().and_then(|all| all.remove("surface")) else {
        return Ok(None);
    };
    arguments::<SurfaceKind>(found).map(Some)
}

/// Kommandoene som ikke virker på én flate: de velger flate eller oppgave selv, eller gjelder hele
/// dokumentet og bytter det ut. De kjøres alltid slik de er, og `surface` er uten virkning.
fn is_surface_bound(command: &str) -> bool {
    !is_plane_command(command)
        && !crate::tasks::handles(command)
        && !["set_surface", "cas_move_to_space", "ui_snapshot", "new_document", "recover"]
            .contains(&command)
}

/// Kjør `work` med flaten `kind` valgt, og la valget stå som det var etterpå, også etter en panic.
/// `Host` er ikke en `Session`, så byttet gjøres rundt kallet.
fn on_surface<R>(host: &mut Host, kind: SurfaceKind, work: impl FnOnce(&mut Host) -> R) -> R {
    let chosen = host.session.selected_surface();
    host.session.swap_surface(kind);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(host)));
    host.session.swap_surface(chosen);
    result.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// Regneark, Python, statistikk, tabellen og sannsynlighet hører til 2D: kommandoene deres virker
/// på planet også når 3D er valgt.
fn is_plane_command(command: &str) -> bool {
    ["sheet_", "stats_", "probability_", "python_", "table_"].iter().any(|p| command.starts_with(p))
}

fn owning_rows(host: &mut Host, command: &str, args: Value) -> Result<Value, Message> {
    if !is_plane_command(command) || host.session.selected_surface() == SurfaceKind::Plane {
        return owning_rows_here(host, command, args);
    }
    on_surface(host, SurfaceKind::Plane, |host| owning_rows_here(host, command, args))
}

fn owning_rows_here(host: &mut Host, command: &str, args: Value) -> Result<Value, Message> {
    // Det kommandoen lager, får en rad i CAS (se `session/owned.rs`).
    if crate::session::MAKES_OBJECTS.contains(&command) {
        let before = host.session.begin_rows();
        let reply = dispatch(host, command, args);
        host.session.end_rows(before);
        return reply;
    }
    dispatch(host, command, args)
}

fn dispatch(host: &mut Host, command: &str, args: Value) -> Result<Value, Message> {
    match command {
        "eval_input" => {
            let a: Typed = arguments(args)?;
            reply(host.session.eval_input_with(&a.text, sliders(a.create_sliders)))
        }
        "update_object" => {
            let a: Update = arguments(args)?;
            reply(host.session.update_objects(&a.ids, &a.patch))
        }
        "delete_object" => reply(host.session.delete_object(arguments::<Id>(args)?.id)),
        "duplicate_object" => reply(host.session.duplicate_object(arguments::<Id>(args)?.id)),
        "set_slider" => {
            let a: Slide = arguments(args)?;
            reply(host.session.set_slider(a.id, a.value, a.gesture))
        }
        "drag_slider" => {
            let a: DragKnob = arguments(args)?;
            reply(host.session.drag_slider(a.id, a.offset_px, a.gesture))
        }
        "sweep_slider" => {
            let a: Sweep = arguments(args)?;
            reply(host.session.sweep_slider(a.id, a.from, &a.frames, a.gesture))
        }
        "move_point" => {
            let a: Move = arguments(args)?;
            reply(host.session.move_point(a.id, a.x, a.y, a.units_per_px, a.gesture))
        }
        "drag_object" => {
            let a: Drag = arguments(args)?;
            reply(host.session.drag_object(a.id, a.dx, a.dy, a.gesture))
        }
        "end_gesture" => reply(host.session.release_gesture(arguments::<Release>(args)?.gesture)),
        "refresh_pending" => reply(host.session.refresh_pending()),
        "pick" => {
            let a: At = arguments(args)?;
            reply(host.session.pick(a.x, a.y, a.units_per_px))
        }
        "objects" => reply(host.session.objects()),
        "draw_list" => {
            let a: View = arguments(args)?;
            let mut list = host.session.draw_list(&a.view, &a.viewport);
            crate::draw::slim(&mut list, &a.viewport);
            reply(GraphicsFrame::new(list, &a.viewport))
        }
        "suggestions" => reply(host.session.suggestions(arguments::<Id>(args)?.id)),
        "apply_suggestion" => {
            let a: Suggest = arguments(args)?;
            reply(host.session.apply_suggestion(a.id, &a.key)?)
        }
        "set_surface" => {
            host.session.set_surface(arguments::<Surface>(args)?.surface);
            reply(host.document_state())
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
        "cas_add_subtask" => reply(host.session.cas_add_subtask()),
        "cas_delete" => reply(host.session.cas_delete_reporting(arguments::<Row>(args)?.row)),
        "cas_show" => {
            let a: Show = arguments(args)?;
            reply(host.session.cas_show_with(a.row, a.shown, sliders(a.create_sliders)))
        }
        "cas_flip" => reply(host.session.cas_flip(arguments::<Row>(args)?.row)),
        "cas_move_to_space" => {
            host.session.cas_move_to_space(arguments::<Row>(args)?.row)?;
            reply(host.document_state())
        }
        "cas_include" => {
            let Include { row, input, included } = arguments::<Include>(args)?;
            reply(host.session.cas_include(row, &input, included))
        }
        "cas_check" => {
            let Check { row, input } = arguments::<Check>(args)?;
            reply(host.session.cas_check(row, &input))
        }
        "cas_interpret" => {
            let a: Interpret = arguments(args)?;
            reply(host.session.cas_interpret(a.row, a.choice))
        }
        "calc_run" => reply(host.calc_run(&arguments::<Text>(args)?.text)),
        "calc_history" => reply(host.calc_history()),
        "calc_clear" => reply(host.calc_clear()),
        "calc_restore" => reply(host.calc_restore()),
        "document_state" => reply(host.document_state()),
        "new_document" => reply(host.new_document()?),
        "recent_files" => reply(host.recent_files()),
        "recoverable" => reply(host.recoverable()),
        "recover" => reply(host.recover(arguments::<Accept>(args)?.accept)?),
        "autosave" => reply(host.autosave()?),
        "app_notices" => reply(host.take_notices()),
        #[cfg(debug_assertions)]
        "test_panic" => crate::guard::test_panic(host, args),
        // Resten hører til en modul: `handles` sier hvilke kommandoer, `rpc` utfører dem.
        c if crate::probability::handles(c) => crate::probability::rpc(&mut host.session, c, args),
        c if crate::settings_rpc::handles(c) => crate::settings_rpc::rpc(host, c, args),
        c if crate::animate::handles(c) => crate::animate::rpc(host, c, args),
        c if crate::custom_tools::handles(c) => crate::custom_tools::rpc(host, c, args),
        c if crate::python::handles(c) => crate::python::rpc(host, c, args),
        c if crate::tasks::handles(c) => crate::tasks::rpc(host, c, args),
        c if crate::answers::handles(c) => crate::answers::rpc(host, c, args),
        c if crate::delivery::handles(c) => crate::delivery::rpc(host, c, args),
        c if crate::trace::handles(c) => crate::trace::rpc(&mut host.session, c, args),
        c if crate::protocol::handles(c) => crate::protocol::rpc(&mut host.session, c, args),
        c if crate::perspectives::handles(c) => crate::perspectives::rpc(host, c, args),
        // Før «sheet_» og «stats_», som ellers ville tatt dem.
        c if crate::sheet::clipboard::handles(c) => {
            crate::sheet::clipboard::rpc(&mut host.session, c, args)
        }
        c if crate::flow::handles(c) => crate::flow::rpc(&mut host.session, c, args),
        c if crate::sheet::handles(c) => crate::sheet::rpc(host, c, args),
        c if crate::stats::handles(c) => crate::stats::rpc(host, c, args),
        c if crate::table::handles(c) => crate::table::rpc(host, c, args),
        c if crate::regression::handles(c) => crate::regression::rpc(host, c, args),
        c if crate::space::handles(c) => crate::space::rpc(&mut host.session, c, args),
        c if crate::conic::handles(c) => crate::conic::rpc(&mut host.session, c, args),
        c if crate::vector_form::handles(c) => crate::vector_form::rpc(&mut host.session, c, args),
        "ui_snapshot" => crate::snapshot::rpc(host, args),
        c if crate::a11y::handles(c) => crate::a11y::rpc(&mut host.session, c, args),
        c if crate::commands_help::handles(c) => {
            crate::commands_help::rpc(&mut host.session, c, args)
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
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
    mut args: Value,
    chooser: &dyn FileChooser,
) -> Result<Value, ErrorDto> {
    // Filkommandoene gjelder hele dokumentet; `surface` fra grensesnittet har ingen virkning.
    take_surface(command, &mut args)?;
    let result = crate::guard::catching(host, || {
        // Noen (import til regnearket, egne verktøy) gjelder likevel den valgte oppgaven.
        check_task(&crate::guard::lock(host), command, &mut args)?;
        // Eksamensreglene for filkommandoer håndheves her, for alle sammen.
        let _running = FileCommand::begin(host, command)?;
        crate::files::run(host, command, args, &Watched { host, chooser })
    });
    Ok(result?)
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
