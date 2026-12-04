//! Kontrakten mot grensesnittet: `ui/src/generated/` skrives fra Rust, og testene feiler når de
//! kommer ut av takt. Oppdater filene med:
//!
//! ```text
//! UPDATE_TS=1 cargo test -p skolecas-api --test contract
//! ```

mod commands;
mod typescript;

use std::path::PathBuf;

use skolecas_api::contract::{
    KNOB_PX, POINT_LABEL_PX, READ_COMMANDS, SHELL_COMMANDS, SLIDER_PX, WRITE_COMMANDS,
};
use skolecas_api::rpc::FILE_COMMANDS;
use typescript::{Entry, input, listed, out};

const DTO: &str = "skolecas-api/src/dto.rs";
const MESSAGE: &str = "skolecas-expr/src/message.rs";
const SETTINGS: &str = "skolecas-api/src/settings.rs";
const MODEL: &str = "skolecas-doc/src/model.rs";
const PROPS: &str = "skolecas-api/src/props.rs";
const LOOK: &str = "skolecas-geo/src/look.rs";
const EXAM: &str = "skolecas-api/src/exam.rs";
const SHEET: &str = "skolecas-api/src/sheet.rs";
const STATS: &str = "skolecas-api/src/stats.rs";
const TABLE: &str = "skolecas-api/src/table.rs";
const TOOLS: &str = "skolecas-api/src/custom_tools.rs";
const ANIMATE: &str = "skolecas-api/src/animate.rs";
const PERSPECTIVES: &str = "skolecas-api/src/perspectives.rs";
const PROTOCOL: &str = "skolecas-api/src/protocol.rs";
const SNAPSHOT: &str = "skolecas-api/src/snapshot.rs";
const SPACE: &str = "skolecas-api/src/space.rs";
const PROBABILITY: &str = "skolecas-api/src/probability.rs";
const CHART: &str = "skolecas-api/src/probability/chart.rs";
const HYPOTHESIS: &str = "skolecas-api/src/hypothesis.rs";

/// Typene grensesnittet bruker. Hjelperegisteret (`commands_help`) og 3D-scenen (satt sammen for
/// hånd i `space.rs`) skrives fortsatt for hånd i TypeScript.
const TYPES: &[Entry] = &[
    out(DTO, "Viewport", "Viewport"),
    out(DTO, "Style", "Style"),
    out(DTO, "DrawItem", "DrawItem"),
    out(DTO, "DrawList", "DrawList"),
    out(DTO, "ObjectKind", "ObjectKind"),
    out(DTO, "ValueDto", "Value"),
    out(DTO, "ResultSign", "ResultSign"),
    out(DTO, "ResultLine", "ResultLine"),
    out(DTO, "Extremum", "Extremum"),
    out(DTO, "SliderDto", "Slider"),
    out(MESSAGE, "Param", "ErrorParam"),
    out(MESSAGE, "Message", "ErrorMessage"),
    out(DTO, "ErrorDto", "EngineError"),
    out(DTO, "ObjectDto", "ObjectDto"),
    input(DTO, "ObjectPatch", "ObjectPatch"),
    out(DTO, "InputResult", "InputResult"),
    out(DTO, "CasMode", "CasMode"),
    out(DTO, "CasStatus", "CasStatus"),
    out(DTO, "CasRowDto", "CasRow"),
    out(DTO, "CasResult", "CasResult"),
    out(DTO, "SuggestionDto", "Suggestion"),
    out(DTO, "SuggestionResult", "SuggestionResult"),
    input(DTO, "ToolClick", "ToolClick"),
    out(DTO, "ToolStatus", "ToolStatus"),
    out(DTO, "ToolResult", "ToolResult"),
    out(DTO, "PickDto", "Pick"),
    out(DTO, "RecentDto", "RecentFile"),
    out(DTO, "DocumentState", "DocumentState"),
    out(DTO, "CalcDto", "CalcAnswer"),
    out(DTO, "CalcTranslation", "CalcTranslation"),
    out(DTO, "CalcResult", "CalcResult"),
    out("skolecas-api/src/conic.rs", "ConicDto", "ConicInfo"),
    out("skolecas-api/src/appdata.rs", "AppNotice", "AppNotice"),
    out("skolecas-api/src/flow.rs", "DeleteReport", "DeleteReport"),
    out("skolecas-api/src/flow.rs", "Substitution", "Substitution"),
    input(SNAPSHOT, "Known", "Known"),
    out(SNAPSHOT, "Snapshot", "Snapshot"),
    out("skolecas-api/src/a11y.rs", "A11yObject", "A11yObject"),
    out("skolecas-api/src/a11y.rs", "A11yView", "A11yView"),
    out(SETTINGS, "DocSettings", "DocSettings"),
    out(SETTINGS, "AppSettings", "AppSettings"),
    out(SETTINGS, "PanelSize", "PanelSize"),
    out(SETTINGS, "LayoutState", "LayoutState"),
    out(SETTINGS, "ViewState", "ViewState"),
    input(SETTINGS, "ViewUpdate", "ViewUpdate"),
    out("skolecas-api/src/camera.rs", "OrbitState", "Orbit"),
    out(MODEL, "Rounding", "Rounding"),
    out(MODEL, "RoundingMode", "RoundingMode"),
    out(MODEL, "AngleUnit", "AngleUnit"),
    out(MODEL, "Labeling", "Labeling"),
    out(MODEL, "GraphicsView", "GraphicsSettings"),
    out(MODEL, "ViewportBounds", "Bounds"),
    out(MODEL, "GridType", "GridType"),
    out(LOOK, "Dash", "Dash"),
    out(LOOK, "PointStyle", "PointStyle"),
    out(LOOK, "LabelContent", "LabelContent"),
    out(PROPS, "PropsDto", "ObjectProps"),
    input(PROPS, "PropsPatch", "PropsPatch"),
    out(PROPS, "PropsResult", "PropsResult"),
    out(EXAM, "ExamEventKind", "ExamEventKind"),
    out(EXAM, "ExamEvent", "ExamEvent"),
    out(EXAM, "ExamCounts", "ExamCounts"),
    out("skolecas-api/src/exam_policy.rs", "ExamRules", "ExamRules"),
    out(EXAM, "ExamStatus", "ExamStatus"),
    out(EXAM, "ExamSummary", "ExamSummary"),
    out("skolecas-api/src/export.rs", "ImageRequest", "ImageRequest"),
    out("skolecas-sheet/src/format.rs", "Align", "Align"),
    out(SHEET, "CellDto", "CellDto"),
    out(SHEET, "SheetView", "SheetView"),
    out(SHEET, "SheetReply", "SheetReply"),
    listed(STATS, "Model", "Model", "MODELS"),
    out(STATS, "StatRow", "StatRow"),
    out(STATS, "BinDto", "Bin"),
    out(STATS, "PlotLabels", "PlotLabels"),
    out(STATS, "AxisEnds", "AxisEnds"),
    out(STATS, "OneVariable", "OneVariable"),
    out(STATS, "Regression", "Regression"),
    out(STATS, "StatsReply", "StatsReply"),
    out(TABLE, "FunctionDto", "FunctionColumn"),
    out(TABLE, "TableRow", "TableRow"),
    out(TABLE, "TableDto", "Table"),
    out(TABLE, "TableReply", "TableReply"),
    out(TABLE, "ManualTable", "ManualTable"),
    out(TABLE, "ManualReply", "ManualReply"),
    out(TABLE, "Numbers", "NumberFields"),
    out(TOOLS, "Scope", "ToolScope"),
    out(TOOLS, "InputInfo", "ToolPart"),
    out(TOOLS, "ToolInfo", "CustomTool"),
    out(TOOLS, "ToolShelves", "Shelves"),
    out(TOOLS, "Candidate", "Candidate"),
    input(TOOLS, "Create", "NewTool"),
    out(ANIMATE, "AnimationFormat", "AnimationFormat"),
    input(ANIMATE, "AnimationRequest", "AnimationRequest"),
    out(ANIMATE, "Animatable", "Animatable"),
    out(ANIMATE, "Progress", "Progress"),
    out("skolecas-api/src/trace.rs", "TraceInfo", "TraceInfo"),
    out(PROTOCOL, "ProtocolStep", "ProtocolStep"),
    out(PROTOCOL, "Protocol", "Protocol"),
    out(PROTOCOL, "Format", "ProtocolFormat"),
    out(PERSPECTIVES, "Perspective", "Perspective"),
    out(PERSPECTIVES, "Scope", "PerspectiveScope"),
    out(PERSPECTIVES, "Perspectives", "Perspectives"),
    out(SPACE, "SceneQuality", "Quality"),
    input(SPACE, "SpaceToolClick", "SpaceClick"),
    out("skolecas-space/src/scene.rs", "Style3", "Style3"),
    listed(PROBABILITY, "Mode", "Mode", "MODES"),
    input(PROBABILITY, "BoundKey", "BoundKey"),
    out(PROBABILITY, "Settings", "Settings"),
    out(PROBABILITY, "FieldError", "FieldError"),
    out(PROBABILITY, "Parameter", "Parameter"),
    out(PROBABILITY, "Bound", "Bound"),
    out(PROBABILITY, "Moments", "Moments"),
    out(PROBABILITY, "Approximation", "Approximation"),
    out(PROBABILITY, "Outcome", "Outcome"),
    out(PROBABILITY, "Computed", "Computed"),
    out(CHART, "Bar", "Bar"),
    out(CHART, "Sample", "Sample"),
    out(CHART, "Chart", "Chart"),
    out(CHART, "Tick", "Tick"),
    out(HYPOTHESIS, "TestSettings", "TestSettings"),
    out(HYPOTHESIS, "Hypotheses", "Hypotheses"),
    out(HYPOTHESIS, "Quantity", "Quantity"),
    out(HYPOTHESIS, "ConfidenceInterval", "ConfidenceInterval"),
    out(HYPOTHESIS, "TestOutcome", "TestOutcome"),
    out(HYPOTHESIS, "TestReply", "TestReply"),
];

/// Felt der Rust sender en tekst grensesnittet kjenner de mulige verdiene til.
const OVERRIDES: &[(&str, &str)] = &[
    ("ConicInfo.subtype", r#""circle" | "ellipse" | "hyperbola" | "parabola" | "degenerate""#),
    ("AppNotice.kind", r#""damaged" | "partial" | "locked" | "newerFormat""#),
    ("ToolClick.xRange", "[number, number] | null"),
    ("ViewUpdate.graphics", "Bounds | null"),
    ("ViewUpdate.graphics2", "Bounds | null"),
    ("AppSettings.language", r#"import("../i18n").Language"#),
    ("CalcTranslation.language", r#"import("../i18n").Language"#),
    ("AppSettings.theme", r#"import("../theme").Theme"#),
    ("ImageRequest.view", "ViewId"),
    ("AnimationRequest.view", "ViewId"),
    ("CellDto.kind", r#""number" | "text" | "error" | "empty""#),
    ("Settings.distribution", "Distribution"),
    ("Settings.params", "Partial<Record<Distribution, Record<string, string>>>"),
    ("Computed.distribution", "Distribution"),
    ("TestSettings.kind", "TestKind"),
    ("TestSettings.alternative", r#""two" | "less" | "greater""#),
    ("TestOutcome.warnings", r#"("smallExpected" | "smallProportion" | "scaledExpected")[]"#),
];

/// Navnene overstyringene over bruker, uten egen type i Rust.
const PRELUDE: &str = r#"import type { Distribution } from "./contract";

export type ViewId = "graphics" | "graphics2";

export const TESTS = [
  "zMean",
  "tMean",
  "proportion",
  "welch",
  "chiFit",
  "chiIndependence",
] as const;
export type TestKind = (typeof TESTS)[number];
"#;

const HEADER: &str = "// GENERERT fra Rust av crates/skolecas-api/tests/contract. Ikke rediger.\n\
// Oppdater med: UPDATE_TS=1 cargo test -p skolecas-api --test contract\n";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn check(name: &str, wanted: &str) {
    let path = root().join("ui/src/generated").join(name);
    if std::env::var_os("UPDATE_TS").is_some() {
        std::fs::create_dir_all(path.parent().expect("mappe")).expect("mappen");
        std::fs::write(&path, wanted).expect("skrive");
        return;
    }
    let found = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(
        found == wanted,
        "ui/src/generated/{name} stemmer ikke med Rust. Kjør: UPDATE_TS=1 cargo test -p \
         skolecas-api --test contract"
    );
}

fn quoted(values: &[&str]) -> String {
    values.iter().map(|v| format!("\n  \"{v}\",")).collect()
}

#[test]
fn generated_types_are_up_to_date() {
    let types = typescript::declarations(&root().join("crates"), TYPES, OVERRIDES);
    check("dto.ts", &format!("{HEADER}{PRELUDE}\n{types}"));
}

#[test]
fn generated_constants_are_up_to_date() {
    let mut commands: Vec<&str> =
        [READ_COMMANDS, WRITE_COMMANDS, SHELL_COMMANDS, &FILE_COMMANDS[..]].concat();
    commands.sort_unstable();
    let union: String = commands.iter().map(|c| format!("\n  | \"{c}\"")).collect();
    let distributions: Vec<&str> =
        skolecas_num::DistributionFamily::ALL.iter().map(|f| f.id()).collect();
    let text = format!(
        "{HEADER}\n\
         /** Alle kommandoene grensesnittet kan sende. */\n\
         export type Command ={union};\n\n\
         /** Kommandoer som kan vise en filvelger. */\n\
         export const FILE_COMMANDS: readonly Command[] = [{files}\n];\n\n\
         export const DISTRIBUTIONS = [{distributions}\n] as const;\n\
         export type Distribution = (typeof DISTRIBUTIONS)[number];\n\n\
         /** Skriftstørrelsen til punktnavn og gliderens tekst, i skjermpiksler. */\n\
         export const POINT_LABEL_PX = {POINT_LABEL_PX};\n\
         /** Lengden på sporet til en glider i grafikkfeltet, i skjermpiksler. */\n\
         export const SLIDER_PX = {SLIDER_PX};\n\
         /** Radien til gliderknotten, i skjermpiksler. */\n\
         export const KNOB_PX = {KNOB_PX};\n\n\
         /** Størrelsen på regnearket. */\n\
         export const SHEET_COLS = {cols};\n\
         export const SHEET_ROWS = {rows};\n\n\
         /** CSS-variablene objekter får farge fra, i rekkefølge. */\n\
         export const OBJECT_PALETTE = [{palette}\n] as const;\n",
        files = quoted(&FILE_COMMANDS),
        distributions = quoted(&distributions),
        cols = skolecas_geo::spreadsheet::MAX_COLS,
        rows = skolecas_geo::spreadsheet::MAX_ROWS,
        palette = quoted(&skolecas_geo::PALETTE),
    );
    check("contract.ts", &text);
}
