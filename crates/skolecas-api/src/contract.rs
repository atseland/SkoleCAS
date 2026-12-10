//! Det grensesnittet og skallet må vite om kommandoene og tegningen. Dette er den ene kilden:
//! `ui/src/generated/` skrives herfra (se `tests/contract`), og skallets motorkø leser listene
//! direkte.

pub use crate::guard::ENGINE_PANIC;
pub use crate::settings::{PYTHON_FONT_SIZES, PYTHON_SPLIT, THEMES, app_ids};

/// Om eksamensmodus kan startes. Det eneste flagget; grensesnittet får det i `ui/src/generated/`.
/// Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07). Koden beholdes for et senere spor med SEB. Ikke slett, ikke slå på uten brukerens beslutning.
pub const EXAM_MODE_ENABLED: bool = false;

/// Visningene i planet.
pub const VIEW_IDS: [&str; 2] = ["graphics", "graphics2"];

/// Foran navnet på et verktøy brukeren har laget, i klikk og verktøyvalg: `custom:Navn`.
pub const CUSTOM_TOOL_PREFIX: &str = "custom:";

/// Valgene i menylinjen som grensesnittet utfører: filvalgene først, så resten, og «Om SkoleCAS»
/// sist.
pub const MENU_ACTIONS: [&str; 8] =
    ["new", "open", "save", "saveAs", "settings", "export", "print", "about"];

/// Navnene på de innebygde verktøyene.
pub fn tool_ids() -> Vec<&'static str> {
    crate::toolbox::ids()
}

/// Kommandoer som bare leser. Skallets motorkø kan hoppe over en eldre bevegelse selv om slike
/// står imellom.
pub const READ_COMMANDS: &[&str] = &[
    "a11y_describe",
    "a11y_speech",
    "a11y_view",
    "anim_objects",
    "answer_figure",
    "answer_view",
    "app_settings",
    "calc_history",
    "cas_rows",
    "cas_substitution",
    "customtool_candidates",
    "customtool_list",
    "delivery_view",
    "document_state",
    "draw_list",
    "exam_status",
    "exam_summary",
    "help_command",
    "help_command_at",
    "help_complete",
    "help_list",
    "number_fields",
    "object_props",
    "objects",
    "perspectives",
    "pick",
    "probability_compute",
    "probability_nudge",
    "probability_settings",
    "probability_test",
    "protocol",
    "python_code",
    "recent_files",
    "recoverable",
    "regression_datasets",
    "regression_models",
    "regression_overlay",
    "render_svg",
    "scene3",
    "sheet_address",
    "sheet_copy",
    "sheet_view",
    "stats_columns",
    "stats_one",
    "stats_regression",
    "suggestions",
    "table_functions",
    "table_manual",
    "table_values",
    "task_list",
    "tool_preview",
    "trace_info",
    "ui_snapshot",
    "view_state",
];

/// Kommandoer som endrer dokumentet, økten eller appens valg, og derfor aldri kan byttes om.
pub const WRITE_COMMANDS: &[&str] = &[
    "a11y_tool_pick",
    "anim_cancel",
    "anim_start",
    "anim_step",
    "answer_set",
    "answer_set_figure",
    "app_notices",
    "apply_suggestion",
    "calc_clear",
    "calc_restore",
    "calc_run",
    "cas_add_subtask",
    "cas_check",
    "cas_delete",
    "cas_eval",
    "cas_flip",
    "cas_include",
    "cas_interpret",
    "cas_move_to_space",
    "cas_show",
    "conic_form",
    "customtool_copy",
    "customtool_create",
    "customtool_delete",
    "customtool_move",
    "customtool_update",
    "delete_object",
    "delete_reporting",
    "delivery_set_header",
    "delivery_set_log",
    "drag_object",
    "drag_slider",
    "duplicate_object",
    "end_gesture",
    "eval_input",
    "exam_end",
    "exam_event",
    "exam_log_seen",
    "exam_start",
    "help_example",
    "move_point",
    "move_slider",
    "new_document",
    "nudge_point",
    "perspective_delete",
    "perspective_save",
    "probability_save",
    "protocol_step",
    "python_set_code",
    "python_to_graphics",
    "recover",
    "redo",
    "refresh_pending",
    "regression_apply",
    "regression_data_set",
    "set_app_settings",
    "set_settings",
    "set_slider",
    "set_surface",
    "set_view_state",
    "sheet_bold",
    "sheet_clear",
    "sheet_clip",
    "sheet_column_width",
    "sheet_copy_paste",
    "sheet_fill",
    "sheet_make_list",
    "sheet_paste",
    "sheet_paste_clip",
    "sheet_set",
    "sheet_structure",
    "sheet_use_points",
    "space_move_point",
    "space_tool_click",
    "stats_to_graphics",
    "sweep_slider",
    "table_manual_set",
    "task_add",
    "task_delete",
    "task_move",
    "task_rename",
    "task_restore",
    "task_select",
    "tool_cancel",
    "tool_click",
    "tool_value",
    "trace_clear",
    "trace_keep",
    "undo",
    "undo_at",
    "update_object",
    "vector_form",
];

/// Kommandoer som setter en absolutt verdi, så en nyere helt erstatter en eldre i samme
/// bevegelse.
pub const SUPERSEDABLE_COMMANDS: &[&str] =
    &["set_slider", "drag_slider", "move_point", "drag_object", "space_move_point", "move_slider"];

/// Lesekommandoer der en nyere for samme visning gjør en eldre i køen overflødig, når bare andre
/// lesinger står imellom: grensesnittet viser uansett bare det nyeste svaret.
pub const SUPERSEDABLE_READS: &[&str] = &["draw_list"];

/// Kommandoer skallet utfører selv; de går ikke til motoren.
pub const SHELL_COMMANDS: &[&str] = &["check_before_closing", "close_window"];

/// Skriftstørrelsen til punktnavn og gliderens tekst, i skjermpiksler.
pub const POINT_LABEL_PX: f64 = 21.0;
/// Lengden på sporet til en glider i grafikkfeltet, i skjermpiksler.
pub const SLIDER_PX: f64 = 140.0;
/// Radien til gliderknotten, i skjermpiksler.
pub const KNOB_PX: f64 = 7.0;
