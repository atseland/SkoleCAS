// Speiler DTO-ene i crates/skolecas-api/src/dto.rs og kommandoene i src-tauri/src/lib.rs.
import { invoke } from "@tauri-apps/api/core";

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
  | { type: "polygon"; points: Vec2[]; style: Style }
  | { type: "circle"; center: Vec2; radius: number; style: Style };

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
  | "expression";

export interface Value {
  text: string;
  latex: string;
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
  slider: Slider | null;
  error: EngineError | null;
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
  | "integral";

export interface CasRow {
  row: number;
  input: string;
  mode: CasMode;
  inputLatex: string;
  output: Value | null;
  status: "ok" | "echo" | "error";
  error: EngineError | null;
}

export type CasResult = { status: "ok"; row: CasRow } | Failure;

export interface Suggestion {
  key: string;
  available: boolean;
}

export interface ToolClick {
  app: string;
  tool: string;
  view: string;
  x: number;
  y: number;
  unitsPerPx: number;
  object: number | null;
}

export interface DocumentState {
  name: string | null;
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
}

export type ViewId = "graphics" | "graphics2";

export const api = {
  evalInput: (text: string) => invoke<InputResult>("eval_input", { text }),
  updateObject: (id: number, patch: ObjectPatch) =>
    invoke<InputResult>("update_object", { id, patch }),
  deleteObject: (id: number) => invoke<boolean>("delete_object", { id }),
  duplicateObject: (id: number) => invoke<InputResult>("duplicate_object", { id }),
  setSlider: (id: number, value: number, gesture: number | null) =>
    invoke<boolean>("set_slider", { id, value, gesture }),
  movePoint: (id: number, x: number, y: number, unitsPerPx: number, gesture: number | null) =>
    invoke<boolean>("move_point", { id, x, y, unitsPerPx, gesture }),
  objects: () => invoke<ObjectDto[]>("objects"),
  drawList: (view: ViewId, viewport: Viewport) => invoke<DrawList>("draw_list", { view, viewport }),
  suggestions: (id: number) => invoke<Suggestion[]>("suggestions", { id }),
  undo: () => invoke<boolean>("undo"),
  redo: () => invoke<boolean>("redo"),
  toolClick: (click: ToolClick) => invoke<void>("tool_click", { click }),
  casRows: () => invoke<CasRow[]>("cas_rows"),
  casEval: (row: number, text: string, mode: CasMode) =>
    invoke<CasResult>("cas_eval", { row, text, mode }),
  casDelete: (row: number) => invoke<boolean>("cas_delete", { row }),
  calculate: (text: string) => invoke<CasResult>("calculate", { text }),
  documentState: () => invoke<DocumentState>("document_state"),
  setUntitledName: (name: string) => invoke<void>("set_untitled_name", { name }),
  saveDocument: () => invoke<void>("save_document"),
  closeWindow: (save: boolean) => invoke<void>("close_window", { save }),
};
