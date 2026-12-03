// Speiler DTO-ene i crates/skolecas-api/src/dto.rs og kommandoene i crates/skolecas-api/src/rpc.rs.
import { call } from "./transport";

export interface Viewport {
  xmin: number;
  xmax: number;
  ymin: number;
  ymax: number;
  widthPx: number;
  heightPx: number;
}

export interface Style {
  /** CSS-farge, eller navnet på en CSS-variabel (`--grid`). */
  color: string;
  width: number;
  dash: number[] | null;
  fillOpacity: number;
  /** Diameter for punkter, skriftstørrelse for tekst. */
  pointSize: number;
}

export type Vec2 = [number, number];

export type DrawItem =
  | { type: "polyline"; points: Vec2[]; style: Style; object: number | null }
  | {
      type: "point";
      pos: Vec2;
      style: Style;
      label: string | null;
      object: number | null;
      draggable: boolean;
    }
  | { type: "text"; pos: Vec2; text: string; style: Style }
  | { type: "polygon"; points: Vec2[]; style: Style; object: number | null }
  | { type: "circle"; center: Vec2; radius: number; style: Style; object: number | null }
  // --- settings/export/exam ---
  | {
      type: "marker";
      pos: Vec2;
      shape: "dot" | "ring" | "cross" | "square" | "diamond";
      style: Style;
      label: string | null;
      object: number | null;
      draggable: boolean;
    }
  | {
      type: "textBox";
      pos: Vec2;
      text: string;
      latex: boolean;
      plain: string;
      style: Style;
      object: number;
      draggable: boolean;
    }
  | { type: "region"; rings: Vec2[][]; style: Style; object: number | null }
  | {
      type: "slider";
      pos: Vec2;
      value: number;
      min: number;
      max: number;
      step: number;
      text: string;
      style: Style;
      object: number;
      fixed: boolean;
    }
  | { type: "background"; color: string }
  // --- dynamics ---
  | { type: "dots"; points: Vec2[]; style: Style; object: number }
  | { type: "ghost"; items: DrawItem[]; object: number };
// --- /settings/export/exam ---

export interface DrawList {
  items: DrawItem[];
}

export type ObjectKind =
  | "number"
  | "function"
  | "equation"
  | "point"
  | "list"
  | "text"
  | "angle"
  | "line"
  | "segment"
  | "ray"
  | "circle"
  | "polygon"
  | "vector"
  | "curve"
  | "inequality"
  // --- 3d ---
  | "point3"
  | "vector3"
  | "line3"
  | "segment3"
  | "plane"
  | "sphere"
  | "circle3"
  | "polygon3"
  | "solid"
  | "surface"
  | "curve3"
  // --- matrix ---
  | "matrix"
  // --- conic ---
  | "conic"
  // --- locus ---
  | "locus"
  // --- dynamics ---
  | "arc"
  | "sector";

export interface Value {
  text: string;
  latex: string;
}

export type ResultSign = "equals" | "approx" | "gives" | "check";

/** Én linje i et svar, med tegnet motoren har valgt. */
export interface ResultLine {
  sign: ResultSign;
  value: Value;
}

export interface Slider {
  value: number;
  min: number;
  max: number;
  step: number;
}

export interface EngineError {
  code: string;
  name: string | null;
  message: string;
}

export interface ObjectDto {
  id: number;
  name: string | null;
  kind: ObjectKind;
  text: string;
  latex: string;
  visible: boolean;
  color: string;
  lineWidth: number;
  exact: boolean;
  exactValue: Value | null;
  decimalValue: Value | null;
  /** Linjene under definisjonen, i formen raden er satt til. */
  result: ResultLine[];
  /** For ekstremalpunkter på en graf: topp- eller bunnpunkt. */
  extremum?: "max" | "min";
  slider: Slider | null;
  error: EngineError | null;
  // --- ytelse ---
  /** Verdien venter på at en dra- eller gliderbevegelse skal slippes. */
  pending?: boolean;
  // --- /ytelse ---
  // --- conic ---
  conic?: import("./conicApi").ConicInfo;
  // --- vector form ---
  /** For objekter som kan være punkt eller vektor: `true` når det er vektoren. */
  vectorForm?: boolean;
  // --- lists ---
  /** For ja/nei-svar (`ErParallell`): svaret. */
  boolean?: boolean;
  // --- dynamics ---
  /** Objektet etterlater et spor. */
  trace?: boolean;
  // --- grafsøk ---
  /** Punktet er funnet ved et numerisk søk i dette intervallet. */
  searched?: [number, number];
  /** Det numeriske søket kunne ikke se alle løsningene. */
  incomplete?: boolean;
  /** --- flyt --- Funksjonen har ingen verdier, og derfor ingen graf. */
  noValues?: boolean;
}

export interface ObjectPatch {
  text?: string;
  visible?: boolean;
  exact?: boolean;
  color?: string;
  lineWidth?: number;
  sliderMin?: number;
  sliderMax?: number;
  sliderStep?: number;
}

/** `start` og `end` er posisjoner i strengen (UTF-16). */
export type Failure = EngineError & { status: "error"; start: number; end: number };

export type InputResult = { status: "ok"; object: ObjectDto } | Failure;

export type CasMode =
  | "exact"
  | "numeric"
  | "solve"
  | "factor"
  | "expand"
  | "derivative"
  | "integral"
  | "nSolve"
  | "keep";

export interface CasRow {
  row: number;
  input: string;
  mode: CasMode;
  inputLatex: string;
  output: Value | null;
  /** Linjene som viser svaret. */
  result: ResultLine[];
  status: "ok" | "echo" | "error";
  error: EngineError | null;
  /** Raden vises som et objekt i grafikken. */
  shown: boolean;
  /** --- flyt --- Navnet raden definerer. */
  defines?: string;
}

export type CasResult = { status: "ok"; row: CasRow } | Failure;

// --- calc ---
export interface CalcAnswer {
  inputLatex: string;
  exact: Value;
  decimal: Value;
  /** Linjene når eksakte svar vises, og når desimaltall vises. */
  result: ResultLine[];
  decimalResult: ResultLine[];
}

export type CalcResult = { status: "ok"; answer: CalcAnswer } | Failure;

export interface Suggestion {
  key: string;
  available: boolean;
}

// --- grafsøk ---
export interface SuggestionResult {
  created: number;
  found: number;
  /** Intervallet det er søkt numerisk i, når det kan finnes flere løsninger utenfor. */
  searched: [number, number] | null;
  incomplete?: boolean;
}
// --- /grafsøk ---

export interface ToolClick {
  app: string;
  tool: string;
  view: string;
  x: number;
  y: number;
  unitsPerPx: number;
  object: number | null;
  /** Synlig x-intervall; skjæringer med grafer søkes der. */
  xRange: [number, number] | null;
}

export interface ToolResult {
  status: "ignored" | "pending" | "needsValue" | "created" | "error";
  selected: number[];
  // --- layout-ux ---
  /** Antall valg så langt, også punkter som ikke er laget ennå. */
  picks: number;
  created: number[];
  error: EngineError | null;
}

export interface Pick {
  id: number;
  point: boolean;
  draggable: boolean;
}

export interface RecentFile {
  path: string;
  name: string;
}

export interface Done {
  /** `false` når brukeren avbrøt filvelgeren. */
  done: boolean;
}

export interface DocumentState {
  name: string | null;
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
  // --- flyt ---
  /** Dokumentets nummer; et annet etter «Ny», «Åpne» og gjenoppretting. */
  generation: number;
  /** Nummeret på innholdet slik det er nå. */
  revision: number;
}

export type ViewId = "graphics" | "graphics2";

// --- filer ---
export interface AppNotice {
  kind: "damaged" | "partial" | "locked" | "newerFormat";
  file?: string;
  /** Navnet på den skadede kopien. */
  movedTo?: string;
  version?: string;
}
// --- /filer ---

export const api = {
  // --- tallformat --- verdiene i tallfelt, lest av motoren.
  numberFields: (texts: string[]) =>
    call<{ values?: number[]; error: EngineError | null }>("number_fields", { texts }),
  evalInput: (text: string) => call<InputResult>("eval_input", { text }),
  updateObject: (id: number, patch: ObjectPatch) =>
    call<InputResult>("update_object", { id, patch }),
  deleteObject: (id: number) => call<boolean>("delete_object", { id }),
  duplicateObject: (id: number) => call<InputResult>("duplicate_object", { id }),
  setSlider: (id: number, value: number, gesture: number | null) =>
    call<boolean>("set_slider", { id, value, gesture }),
  movePoint: (id: number, x: number, y: number, unitsPerPx: number, gesture: number | null) =>
    call<boolean>("move_point", { id, x, y, unitsPerPx, gesture }),
  dragObject: (id: number, dx: number, dy: number, gesture: number) =>
    call<boolean>("drag_object", { id, dx, dy, gesture }),
  // --- ytelse ---
  endGesture: (gesture: number) => call<boolean>("end_gesture", { gesture }),
  refreshPending: () => call<boolean>("refresh_pending"),
  // --- /ytelse ---
  pick: (x: number, y: number, unitsPerPx: number) =>
    call<Pick | null>("pick", { x, y, unitsPerPx }),
  objects: () => call<ObjectDto[]>("objects"),
  drawList: (view: ViewId, viewport: Viewport) => call<DrawList>("draw_list", { view, viewport }),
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
  casDelete: (row: number) => call<boolean>("cas_delete", { row }),
  // --- cas ---
  casShow: (row: number, shown: boolean) => call<CasResult>("cas_show", { row, shown }),
  // --- calc ---
  calculate: (text: string, answers: string[]) => call<CalcResult>("calculate", { text, answers }),
  documentState: () => call<DocumentState>("document_state"),
  setUntitledName: (name: string) => call<void>("set_untitled_name", { name }),
  newDocument: () => call<void>("new_document"),
  save: (saveAs: boolean) => call<Done>("save", { saveAs }),
  open: (path: string | null) => call<Done>("open", { path }),
  recentFiles: () => call<RecentFile[]>("recent_files"),
  recoverable: () => call<string | null>("recoverable"),
  recover: (accept: boolean) => call<void>("recover", { accept }),
  // --- filer ---
  appNotices: () => call<AppNotice[]>("app_notices"),
  closeWindow: (save: boolean) => call<boolean>("close_window", { save }),
};
