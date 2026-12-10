// GENERERT fra Rust av crates/skolecas-api/tests/contract. Ikke rediger.
// Oppdater med: UPDATE_TS=1 cargo test -p skolecas-api --test contract

/** Alle kommandoene grensesnittet kan sende. */
export type Command =
  | "a11y_describe"
  | "a11y_speech"
  | "a11y_tool_pick"
  | "a11y_view"
  | "anim_cancel"
  | "anim_objects"
  | "anim_save"
  | "anim_start"
  | "anim_step"
  | "answer_figure"
  | "answer_set"
  | "answer_set_figure"
  | "answer_view"
  | "app_notices"
  | "app_settings"
  | "apply_suggestion"
  | "calc_clear"
  | "calc_history"
  | "calc_restore"
  | "calc_run"
  | "cas_add_subtask"
  | "cas_check"
  | "cas_delete"
  | "cas_eval"
  | "cas_flip"
  | "cas_include"
  | "cas_interpret"
  | "cas_move_to_space"
  | "cas_rows"
  | "cas_show"
  | "cas_substitution"
  | "check_before_closing"
  | "close_window"
  | "conic_form"
  | "customtool_candidates"
  | "customtool_copy"
  | "customtool_create"
  | "customtool_delete"
  | "customtool_export"
  | "customtool_import"
  | "customtool_list"
  | "customtool_move"
  | "customtool_update"
  | "delete_object"
  | "delete_reporting"
  | "delivery_set_header"
  | "delivery_set_log"
  | "delivery_view"
  | "document_state"
  | "drag_object"
  | "drag_slider"
  | "draw_list"
  | "duplicate_object"
  | "end_gesture"
  | "eval_input"
  | "exam_end"
  | "exam_event"
  | "exam_log_seen"
  | "exam_save_log"
  | "exam_start"
  | "exam_status"
  | "exam_summary"
  | "export_csv"
  | "export_markdown"
  | "export_pdf"
  | "export_png"
  | "export_protocol"
  | "export_svg"
  | "help_command"
  | "help_command_at"
  | "help_complete"
  | "help_example"
  | "help_list"
  | "move_point"
  | "move_slider"
  | "new_document"
  | "nudge_point"
  | "number_fields"
  | "object_props"
  | "objects"
  | "open"
  | "perspective_delete"
  | "perspective_save"
  | "perspectives"
  | "pick"
  | "probability_compute"
  | "probability_nudge"
  | "probability_save"
  | "probability_settings"
  | "probability_test"
  | "protocol"
  | "protocol_step"
  | "python_code"
  | "python_export_file"
  | "python_open_file"
  | "python_save_bytes"
  | "python_set_code"
  | "python_to_graphics"
  | "recent_files"
  | "recover"
  | "recoverable"
  | "redo"
  | "refresh_pending"
  | "regression_apply"
  | "regression_data_set"
  | "regression_datasets"
  | "regression_models"
  | "regression_overlay"
  | "render_svg"
  | "save"
  | "scene3"
  | "set_app_settings"
  | "set_settings"
  | "set_slider"
  | "set_surface"
  | "set_view_state"
  | "sheet_address"
  | "sheet_bold"
  | "sheet_clear"
  | "sheet_clip"
  | "sheet_column_width"
  | "sheet_copy"
  | "sheet_copy_paste"
  | "sheet_export_csv"
  | "sheet_fill"
  | "sheet_import_csv"
  | "sheet_make_list"
  | "sheet_paste"
  | "sheet_paste_clip"
  | "sheet_set"
  | "sheet_structure"
  | "sheet_use_points"
  | "sheet_view"
  | "space_move_point"
  | "space_tool_click"
  | "stats_columns"
  | "stats_one"
  | "stats_regression"
  | "stats_to_graphics"
  | "suggestions"
  | "sweep_slider"
  | "table_functions"
  | "table_manual"
  | "table_manual_set"
  | "table_values"
  | "task_add"
  | "task_delete"
  | "task_list"
  | "task_move"
  | "task_rename"
  | "task_restore"
  | "task_select"
  | "tool_cancel"
  | "tool_click"
  | "tool_preview"
  | "tool_value"
  | "trace_clear"
  | "trace_info"
  | "trace_keep"
  | "ui_snapshot"
  | "undo"
  | "undo_at"
  | "update_object"
  | "vector_form"
  | "view_state";

/** Kommandoer som kan vise en filvelger. */
export const FILE_COMMANDS: readonly Command[] = [
  "anim_save",
  "customtool_export",
  "customtool_import",
  "save",
  "open",
  "export_svg",
  "export_png",
  "export_markdown",
  "export_csv",
  "exam_save_log",
  "export_protocol",
  "export_pdf",
  "sheet_import_csv",
  "sheet_export_csv",
  "python_open_file",
  "python_export_file",
  "python_save_bytes",
];

export const DISTRIBUTIONS = [
  "binomial",
  "hypergeometric",
  "poisson",
  "normal",
  "uniform",
  "exponential",
  "studentT",
  "chiSquared",
] as const;
export type Distribution = (typeof DISTRIBUTIONS)[number];
export const LANGUAGES = [
  "nb",
  "nn",
  "en",
] as const;
export type Language = (typeof LANGUAGES)[number];
export const THEMES = [
  "system",
  "light",
  "dark",
] as const;
export type Theme = (typeof THEMES)[number];
export const APPS = [
  "cas",
  "threeD",
  "sheet",
  "python",
  "probability",
  "calculator",
] as const;
export type AppId = (typeof APPS)[number];
export const VIEWS = [
  "graphics",
  "graphics2",
] as const;
export type ViewId = (typeof VIEWS)[number];
export const MENU_ACTIONS = [
  "new",
  "open",
  "save",
  "saveAs",
  "settings",
  "export",
  "print",
  "about",
] as const;
export type MenuAction = (typeof MENU_ACTIONS)[number];
export const TOOL_IDS = [
  "move",
  "point",
  "pointOnObject",
  "intersect",
  "midpoint",
  "line",
  "segment",
  "segmentFixed",
  "ray",
  "vector",
  "parallel",
  "perpendicular",
  "perpBisector",
  "angleBisector",
  "tangents",
  "polygon",
  "regularPolygon",
  "circle",
  "circleRadius",
  "circle3",
  "angle",
  "distance",
  "area",
  "slope",
  "reflect",
  "rotate",
  "translate",
  "dilate",
  "slider",
  "ellipse",
  "hyperbola",
  "parabola",
  "conic5",
  "locus",
  "median",
  "centroid",
  "circumcenter",
  "incenter",
  "incircle",
  "arc",
  "arc3",
  "sector",
  "sector3",
  "semicircle",
  "compass",
  "text",
  "plane",
  "sphere",
  "prism",
  "pyramid",
  "volume",
] as const;
export type ToolId = (typeof TOOL_IDS)[number];

/** Feilkoden når motoren har krasjet og blitt startet på nytt. */
export const ENGINE_PANIC = "enginePanic";
/** Foran navnet på et verktøy brukeren har laget. */
export const CUSTOM_TOOL_PREFIX = "custom:";

/** Om eksamensmodus kan startes. Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07); se docs/eksamensmodus.md. */
export const EXAM_MODE_ENABLED = false;

/** Skriftstørrelsen til punktnavn og gliderens tekst, i skjermpiksler. */
export const POINT_LABEL_PX = 21;
/** Lengden på sporet til en glider i grafikkfeltet, i skjermpiksler. */
export const SLIDER_PX = 140;
/** Radien til gliderknotten, i skjermpiksler. */
export const KNOB_PX = 7;

/** Skriftstørrelsene i Python-editoren. */
export const PYTHON_FONT_SIZES = [12, 13, 14, 15, 16, 18, 20, 22, 24, 28, 32] as const;
/** Grensene for kodefeltets andel av bredden, i prosent. */
export const PYTHON_SPLIT_MIN = 25;
export const PYTHON_SPLIT_MAX = 75;

/** Størrelsen på regnearket. */
export const SHEET_COLS = 702;
export const SHEET_ROWS = 9999;

/** CSS-variablene objekter får farge fra, i rekkefølge. */
export const OBJECT_PALETTE = [
  "--obj-1",
  "--obj-2",
  "--obj-3",
  "--obj-4",
  "--obj-5",
  "--obj-6",
] as const;
