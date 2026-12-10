// Kommandoene i crates/skolecas-api/src/rpc.rs. Typene genereres fra Rust (ui/src/generated).
import { call } from "./transport";
import type {
  DeleteReport,
  Viewport,
  Style,
  DrawItem,
  DrawList,
  ObjectKind,
  Value,
  ResultSign,
  ResultLine,
  Slider,
  EngineError,
  ObjectDto,
  ObjectPatch,
  InputResult,
  CasMode,
  CasInterpretation,
  Interpretation,
  CasRow,
  CasResult,
  Substitution,
  CalcAnswer,
  Suggestion,
  SuggestionResult,
  ToolClick,
  ToolResult,
  Pick,
  RecentFile,
  DocumentState,
  Known,
  Snapshot,
  ViewId,
  AppNotice,
  Done,
  NumberFields,
  SweepPhase,
  SurfaceKind,
  GraphicsFrame,
  CalcEntry,
  CalcRun,
} from "./generated/dto";
export type {
  Viewport,
  Style,
  DrawItem,
  DrawList,
  ObjectKind,
  Value,
  ResultSign,
  ResultLine,
  Slider,
  EngineError,
  ObjectDto,
  ObjectPatch,
  InputResult,
  CasMode,
  CasInterpretation,
  Interpretation,
  CasRow,
  CasResult,
  Substitution,
  CalcAnswer,
  Suggestion,
  SuggestionResult,
  ToolClick,
  ToolResult,
  Pick,
  RecentFile,
  DocumentState,
  Known,
  Snapshot,
  ViewId,
  AppNotice,
  Done,
  NumberFields,
  SweepPhase,
  SurfaceKind,
  GraphicsFrame,
  CalcEntry,
  CalcRun,
};

export type Vec2 = [number, number];

/** `start` og `end` er posisjoner i strengen (UTF-16). */
export type Failure = Extract<InputResult, { status: "error" }>;

export const api = {
  // Verdiene i tallfelt, lest av motoren.
  numberFields: (texts: string[]) =>
    call<NumberFields>("number_fields", { texts }),
  /** `createSliders` lager glidere for navn som ikke er definert; ellers avvises inntastingen. */
  evalInput: (text: string, createSliders = false) =>
    call<InputResult>("eval_input", { text, createSliders }),
  /** Endre definisjon, utseende eller innstillinger, som ett angresteg. */
  updateObjects: (ids: number[], patch: ObjectPatch) =>
    call<InputResult>("update_object", { ids, patch }),
  updateObject: (id: number, patch: ObjectPatch) =>
    call<InputResult>("update_object", { ids: [id], patch }),
  deleteObject: (id: number) => call<boolean>("delete_object", { id }),
  duplicateObject: (id: number) => call<InputResult>("duplicate_object", { id }),
  setSlider: (id: number, value: number, gesture: number | null) =>
    call<boolean>("set_slider", { id, value, gesture }),
  /** Dra knotten til `offsetPx` fra venstre ende av sporet. */
  dragSlider: (id: number, offsetPx: number, gesture: number) =>
    call<boolean>("drag_slider", { id, offsetPx, gesture }),
  /** `frames` er sekundene hvert bilde siden forrige kall varte, `from` svaret på det kallet. */
  sweepSlider: (id: number, from: SweepPhase | null, frames: number[], gesture: number) =>
    call<SweepPhase | null>("sweep_slider", { id, from, frames, gesture }),
  movePoint: (id: number, x: number, y: number, unitsPerPx: number, gesture: number | null) =>
    call<boolean>("move_point", { id, x, y, unitsPerPx, gesture }),
  dragObject: (id: number, dx: number, dy: number, gesture: number) =>
    call<boolean>("drag_object", { id, dx, dy, gesture }),
  endGesture: (gesture: number) => call<boolean>("end_gesture", { gesture }),
  refreshPending: () => call<boolean>("refresh_pending"),
  pick: (x: number, y: number, unitsPerPx: number) =>
    call<Pick | null>("pick", { x, y, unitsPerPx }),
  objects: () => call<ObjectDto[]>("objects"),
  drawList: (view: ViewId, viewport: Viewport) =>
    call<GraphicsFrame>("draw_list", { view, viewport }),
  suggestions: (id: number) => call<Suggestion[]>("suggestions", { id }),
  applySuggestion: (id: number, key: string) =>
    call<SuggestionResult>("apply_suggestion", { id, key }),
  undo: () => call<boolean>("undo"),
  redo: () => call<boolean>("redo"),
  toolClick: (click: ToolClick) => call<ToolResult>("tool_click", { click }),
  toolValue: (text: string) => call<ToolResult>("tool_value", { text }),
  toolCancel: () => call<boolean>("tool_cancel"),
  toolPreview: (tool: string, viewport: Viewport, x: number, y: number) =>
    call<DrawList>("tool_preview", { tool, viewport, x, y }),
  casRows: () => call<CasRow[]>("cas_rows"),
  casEval: (row: number, text: string, mode: CasMode) =>
    call<CasResult>("cas_eval", { row, text, mode }),
  /** Legg neste ledige deloppgavemerke til nederst; motoren velger bokstaven og raden. */
  casAddSubtask: () => call<CasResult>("cas_add_subtask"),
  /** Slett raden med det som bygger på objektet den viser; rapporten sier hva som gikk med. */
  casDelete: (row: number) => call<DeleteReport | null>("cas_delete", { row }),
  casSubstitution: (row: number, text: string, variable: string, value: string) =>
    call<Substitution | null>("cas_substitution", { row, text, variable, value }),
  /** Velg om raden er en definisjon eller en likning; uten valg gjelder reglene igjen. */
  casInterpret: (row: number, choice?: Interpretation) =>
    call<CasResult>("cas_interpret", { row, choice: choice ?? null }),
  /** Gjør en nektet `=`-rad om til en sjekk: `a = 3` blir `a == 3`. */
  casCheck: (row: number, input: string) => call<CasResult>("cas_check", { row, input }),
  casShow: (row: number, shown: boolean, createSliders = false) =>
    call<CasResult>("cas_show", { row, shown, createSliders }),
  /** Bytt svaret i raden til den andre formen enn dokumentets svarform, eller tilbake. */
  casFlip: (row: number) => call<CasResult>("cas_flip", { row }),
  /**
   * Flytt en 2D-rad med tilbudet `moveToSpace` til sist i 3D og velg 3D. Svaret er det samme som
   * `setSurface`. To angresteg, ett per flate. Feiler med `cas.cannotMove` uten tilbudet.
   */
  casMoveToSpace: (row: number) => call<DocumentState>("cas_move_to_space", { row }),
  /** Regn ut med de tidligere svarene som `ans`; motoren husker utregningen. */
  calcRun: (text: string) => call<CalcRun>("calc_run", { text }),
  calcHistory: () => call<CalcEntry[]>("calc_history"),
  calcClear: () => call<boolean>("calc_clear"),
  calcRestore: () => call<CalcEntry[]>("calc_restore"),
  documentState: () => call<DocumentState>("document_state"),
  /** Velg flaten (2D eller 3D); alle andre kommandoer gjelder den valgte flaten. */
  setSurface: (surface: SurfaceKind) => call<DocumentState>("set_surface", { surface }),
  /** Alt som vises etter en endring; lister merket i `known` utelates når de er uendret. */
  snapshot: (known: Known) => call<Snapshot>("ui_snapshot", { known }),
  newDocument: () => call<void>("new_document"),
  save: (saveAs: boolean) => call<Done>("save", { saveAs }),
  open: (path: string | null) => call<Done>("open", { path }),
  recentFiles: () => call<RecentFile[]>("recent_files"),
  recoverable: () => call<string | null>("recoverable"),
  recover: (accept: boolean) => call<void>("recover", { accept }),
  appNotices: () => call<AppNotice[]>("app_notices"),
  closeWindow: (save: boolean) => call<boolean>("close_window", { save }),
};
