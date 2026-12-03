// Kommandoene for innstillinger, egenskaper, eksport og eksamensmodus. Speiler
// crates/skolecas-api/src/{settings,props,export,exam}.rs.
import { call } from "./transport";
import type {
  RoundingMode,
  AngleUnit,
  Labeling,
  GridType,
  Bounds,
  GraphicsSettings,
  DocSettings,
  AppSettings,
  LayoutState,
  ViewState,
  ViewUpdate,
  Dash,
  PointStyle,
  LabelContent,
  ObjectProps,
  PropsPatch,
  PropsResult,
  ImageRequest,
  ExamCounts,
  ExamStatus,
  ExamSummary,
  ExamEventKind,
} from "./generated/dto";
export type {
  RoundingMode,
  AngleUnit,
  Labeling,
  GridType,
  Bounds,
  GraphicsSettings,
  DocSettings,
  AppSettings,
  LayoutState,
  ViewState,
  ViewUpdate,
  Dash,
  PointStyle,
  LabelContent,
  ObjectProps,
  PropsPatch,
  PropsResult,
  ImageRequest,
  ExamCounts,
  ExamStatus,
  ExamSummary,
  ExamEventKind,
};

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
