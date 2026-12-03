// Kommandoene for innstillinger, egenskaper, eksport og eksamensmodus. Speiler
// crates/skolecas-api/src/{settings,props,export,exam}.rs.
import type { EngineError, ViewId, Viewport } from "./api";
import type { Language } from "./i18n";
import type { Theme } from "./theme";
import { call } from "./transport";

export type RoundingMode = "decimals" | "significantFigures";
export type AngleUnit = "standard" | "degrees" | "radians";
export type Labeling = "automatic" | "pointsOnly" | "off";
export type GridType = "major" | "majorAndMinor" | "isometric" | "polar";

export interface Bounds {
  xmin: number;
  xmax: number;
  ymin: number;
  ymax: number;
}

export interface GraphicsSettings {
  viewport: Bounds;
  axesVisible: boolean;
  gridVisible: boolean;
  gridType: GridType;
  numbersVisible: boolean;
  xLabel: string;
  yLabel: string;
  lockRatio: boolean;
  ratio: number;
  background: string;
  viewportSaved: boolean;
}

export interface DocSettings {
  rounding: { mode: RoundingMode; digits: number };
  angleUnit: AngleUnit;
  labeling: Labeling;
  graphics: GraphicsSettings;
  graphics2: GraphicsSettings;
}

export interface AppSettings {
  language: Language | null;
  theme: Theme | null;
  fontSize: number | null;
  defaults: DocSettings;
}

export interface LayoutState {
  app: string;
  perspective: boolean;
  panels: { id: string; size: number }[];
}

export interface ViewState {
  generation: number;
  settings: DocSettings;
  layout: LayoutState | null;
  graphics: Bounds | null;
  graphics2: Bounds | null;
  // --- camera ---
  camera: import("./space/camera").Orbit | null;
}

export interface ViewUpdate {
  generation: number;
  layout: LayoutState;
  graphics: Bounds | null;
  graphics2: Bounds | null;
  // --- camera ---
  camera: import("./space/camera").Orbit;
}

export type Dash = "auto" | "solid" | "dashed" | "dotted" | "dashDot";
export type PointStyle = "dot" | "ring" | "cross" | "square" | "diamond";
export type LabelContent = "name" | "nameAndValue" | "value" | "caption";

export interface ObjectProps {
  id: number;
  name: string;
  kind: string;
  definition: string;
  caption: string;
  visible: boolean;
  labelVisible: boolean;
  labelContent: LabelContent;
  color: string;
  lineWidth: number;
  dash: Dash;
  pointStyle: PointStyle;
  pointSize: number;
  fillOpacity: number;
  condition: string;
  layer: number;
  fixed: boolean;
  selectable: boolean;
  hasSlider: boolean;
  sliderShown: boolean;
  // --- dynamics ---
  trace: boolean;
  breakpoint: boolean;
  /** Uttrykkene bak en dynamisk farge: fargetonen, eller rødt, grønt og blått. */
  colorRule: string[];
}

export type PropsPatch = Partial<Omit<ObjectProps, "id" | "kind" | "hasSlider">> & {
  sliderAt?: [number, number];
};

export type PropsResult = { status: "ok" } | { status: "error"; field: string; error: EngineError };

export interface ImageRequest {
  view: ViewId;
  viewport: Viewport;
  scale: number;
  transparent: boolean;
}

export interface ExamCounts {
  focusLosses: number;
  closeAttempts: number;
  minimizeAttempts: number;
  pasteBlocked: number;
  restarts: number;
  fileDialogs: number;
  dialogSeconds: number;
  dialogFocusLosses: number;
}

export interface ExamStatus extends ExamCounts {
  active: boolean;
  started: number;
  now: number;
  blockPaste: boolean;
  /** Det finnes en logg fra en avsluttet eksamen. */
  log: boolean;
  /** Den loggen er verken lagret eller lukket. */
  logPending: boolean;
}

export interface ExamSummary extends ExamCounts {
  started: number;
  ended: number;
}

export type ExamEventKind =
  | "focusLost"
  | "focusGained"
  | "closeAttempt"
  | "minimizeAttempt"
  | "pasteBlocked";

type Done = { done: boolean };

export const prefsApi = {
  appSettings: () => call<AppSettings>("app_settings"),
  setAppSettings: (settings: AppSettings) => call<AppSettings>("set_app_settings", { settings }),
  setSettings: (settings: DocSettings) => call<DocSettings>("set_settings", { settings }),
  viewState: () => call<ViewState>("view_state"),
  setViewState: (update: ViewUpdate) => call<boolean>("set_view_state", { update }),
  objectProps: (ids: number[]) => call<ObjectProps[]>("object_props", { ids }),
  setProps: (ids: number[], patch: PropsPatch) =>
    call<PropsResult>("set_props", { ids, patch }),
  moveSlider: (id: number, x: number, y: number, gesture: number) =>
    call<boolean>("move_slider", { id, x, y, gesture }),
  renderSvg: (request: ImageRequest) => call<string>("render_svg", { ...request }),
  saveSvg: (request: ImageRequest) => call<Done>("export_svg", { ...request }),
  savePng: (data: string) => call<Done>("export_png", { data }),
  saveMarkdown: () => call<Done>("export_markdown"),
  saveCsv: () => call<Done>("export_csv"),
  examStart: (blockPaste: boolean) =>
    call<ExamStatus>("exam_start", {
      blockPaste,
      utcOffsetMinutes: -new Date().getTimezoneOffset(),
    }),
  examStatus: () => call<ExamStatus>("exam_status"),
  examEvent: (kind: ExamEventKind) => call<ExamStatus>("exam_event", { kind }),
  examEnd: () => call<ExamSummary>("exam_end"),
  saveExamLog: () => call<Done>("exam_save_log"),
  examSummary: () => call<ExamSummary | null>("exam_summary"),
  examLogSeen: () => call<ExamStatus>("exam_log_seen"),
};
