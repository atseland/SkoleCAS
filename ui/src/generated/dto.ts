// GENERERT fra Rust av crates/skolecas-api/tests/contract. Ikke rediger.
// Oppdater med: UPDATE_TS=1 cargo test -p skolecas-api --test contract
import type { Distribution } from "./contract";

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

/** Utsnitt av verdensplanet og størrelsen det tegnes i (CSS-piksler). */
export interface Viewport {
  xmin: number;
  xmax: number;
  ymin: number;
  ymax: number;
  widthPx: number;
  heightPx: number;
}

/** Utseendet til et tegneelement. Mål er i skjermpiksler. */
export interface Style {
  /** CSS-farge, eller navnet på en CSS-variabel (`--grid`) slik at temaet bestemmer fargen. */
  color: string;
  /** Strektykkelse. */
  width: number;
  /** Vekselvis strek og mellomrom; `None` er heltrukken linje. */
  dash: number[] | null;
  fillOpacity: number;
  /** Diameter for punkter, skriftstørrelse for tekst. */
  pointSize: number;
}

/** Ett primitivt tegneelement i verdenskoordinater. */
export type DrawItem =
  | { type: "polyline"; points: [number, number][]; style: Style; object: number | null }
  | { type: "point"; pos: [number, number]; style: Style; label: string | null; object: number | null; draggable: boolean }
  | { type: "text"; pos: [number, number]; text: string; style: Style }
  | { type: "polygon"; points: [number, number][]; style: Style; object: number | null }
  | { type: "circle"; center: [number, number]; radius: number; style: Style; object: number | null }
  | { type: "marker"; pos: [number, number]; shape: PointStyle; style: Style; label: string | null; object: number | null; draggable: boolean }
  | { type: "textBox"; pos: [number, number]; text: string; latex: boolean; plain: string; style: Style; object: number; draggable: boolean }
  | { type: "region"; rings: [number, number][][]; style: Style; object: number | null }
  | { type: "slider"; pos: [number, number]; value: number; min: number; max: number; step: number; text: string; style: Style; object: number; fixed: boolean }
  | { type: "background"; color: string }
  | { type: "dots"; points: [number, number][]; style: Style; object: number }
  | { type: "ghost"; items: DrawItem[]; object: number };

/** Tegneliste; elementene tegnes i rekkefølge. */
export interface DrawList {
  items: DrawItem[];
}

/** Hva slags objekt en rad i algebrafeltet er. */
export type ObjectKind = "number" | "function" | "equation" | "point" | "list" | "text" | "angle" | "line" | "segment" | "ray" | "circle" | "polygon" | "vector" | "curve" | "inequality" | "point3" | "vector3" | "line3" | "segment3" | "plane" | "sphere" | "circle3" | "polygon3" | "solid" | "surface" | "curve3" | "conic" | "matrix" | "locus" | "arc" | "sector";

/** En utregnet verdi, klar til visning. */
export interface Value {
  text: string;
  latex: string;
}

/** Tegnet foran en resultatlinje. */
export type ResultSign = "equals" | "approx" | "gives" | "check";

/** Én linje i et svar, klar til visning. */
export interface ResultLine {
  sign: ResultSign;
  value: Value;
}

/** Hva slags ekstremalpunkt et punkt er. */
export type Extremum = "max" | "min";

/** Innstillingene til en glider. */
export interface Slider {
  value: number;
  min: number;
  max: number;
  step: number;
}

/** En verdi i en melding. */
export type ErrorParam = string | ErrorMessage | ErrorParam[];

/** En melding: koden grensesnittet oversetter, med verdiene den fylles ut med. */
export interface ErrorMessage {
  code: string;
  params?: Record<string, ErrorParam>;
}

/**
 * En feil fra motoren, i samme form overalt: koden og parametrene grensesnittet oversetter ut
 * fra (`error.<code>` i feilkatalogen), og teksten på bokmål som reserve for ukjente koder.
 */
export interface EngineError {
  code: string;
  params?: Record<string, ErrorParam>;
  message: string;
}

/** Et objekt i algebrafeltet. */
export interface ObjectDto {
  id: number;
  name: string | null;
  kind: ObjectKind;
  /** Kanonisk tekstform. */
  text: string;
  latex: string;
  visible: boolean;
  /** Navnet på CSS-variabelen med objektets farge. */
  color: string;
  /** Strektykkelse i grafikkvisningen. */
  lineWidth: number;
  /** Vises eksakt (`true`) eller som desimaltall. */
  exact: boolean;
  /** Eksakt forenklet form fra CAS, når den finnes og skiller seg fra definisjonen. */
  exactValue: Value | null;
  /** Desimalverdien, for objekter som har en tallverdi som ikke står i definisjonen. */
  decimalValue: Value | null;
  /** Linjene som vises under definisjonen, i formen raden er satt til. */
  result: ResultLine[];
  /** For ekstremalpunkter på en graf: topp- eller bunnpunkt. */
  extremum?: Extremum;
  slider: Slider | null;
  error: EngineError | null;
  /** Verdien venter på at en dra- eller gliderbevegelse skal slippes. */
  pending?: boolean;
  /** Undertype og likningsform for kjeglesnitt. */
  conic?: ConicInfo;
  /** For objekter som kan være punkt eller vektor: `true` når det er vektoren. */
  vectorForm?: boolean;
  /** For ja/nei-svar (`ErParallell`): svaret. */
  boolean?: boolean;
  /** Objektet etterlater et spor. */
  trace?: boolean;
  /** Punktet er funnet ved et numerisk søk i dette intervallet; det kan finnes flere utenfor. */
  searched?: [number, number];
  /** Det numeriske søket bak punktet kunne ikke se alle løsningene, så det kan mangle noen. */
  incomplete?: boolean;
  /** En funksjon det ikke ble funnet noen verdier for, så den har ingen graf. */
  noValues?: boolean;
  /** Forklaringen under en tom løsningsmengde. */
  note?: EngineError;
}

/** Endringer av et objekt. Felter som mangler, beholdes. */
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

/** Svaret på en inntasting eller redigering. */
export type InputResult =
  | { status: "ok"; object: ObjectDto }
  | ({ status: "error"; start: number; end: number } & EngineError);

/** Knappen som ble brukt på en CAS-rad. */
export type CasMode = "exact" | "numeric" | "solve" | "factor" | "expand" | "derivative" | "integral" | "nSolve" | "keep";

/** Hvor godt utfallet av en CAS-rad er. */
export type CasStatus = "ok" | "error";

/** En nummerert rad i CAS-visningen. */
export interface CasRow {
  /** Radnummeret, fra 1. Brukes i `$n`. */
  row: number;
  input: string;
  mode: CasMode;
  inputLatex: string;
  output: Value | null;
  /** Linjene som viser svaret. */
  result: ResultLine[];
  status: CasStatus;
  error: EngineError | null;
  /** Raden vises som et objekt i grafikken. */
  shown: boolean;
  /** Navnet raden definerer for senere rader. */
  defines?: string;
  /** Forklaringen under svaret: hva en tom løsningsmengde betyr, eller hvordan en likning løses. */
  note?: EngineError;
}

/** Svaret fra `cas_eval`. */
export type CasResult =
  | { status: "ok"; row: CasRow }
  | ({ status: "error"; start: number; end: number } & EngineError);

/** Et forslag til noe man kan gjøre med et objekt. Grensesnittet oversetter `key`. */
export interface Suggestion {
  key: string;
  /** `false` så lenge ingen motor kan utføre forslaget. */
  available: boolean;
}

/** Utfallet av et forslag på en graf. */
export interface SuggestionResult {
  /** Antall nye punkter. */
  created: number;
  /** Antall løsninger, også dem som fantes som punkter fra før. */
  found: number;
  /** Intervallet det er søkt numerisk i, når det kan finnes flere løsninger utenfor. */
  searched: [number, number] | null;
  /** Det numeriske søket kunne ikke se alle løsningene i intervallet. */
  incomplete?: boolean;
}

/** Et klikk i en visning med et verktøy valgt. */
export interface ToolClick {
  app: string;
  tool: string;
  view: string;
  /** Klikket i verdenskoordinater. */
  x: number;
  y: number;
  /** Verdensenheter per skjermpiksel, til treffsøking. */
  unitsPerPx: number;
  /** Objektet under pekeren, hvis noe. Treffsøket gjøres uansett i Rust. */
  object: number | null;
  /** Synlig `x`-intervall; skjæringer med grafer søkes der. */
  xRange?: [number, number] | null;
}

/** Hva et klikk med et verktøy førte til. */
export type ToolStatus = "ignored" | "pending" | "needsValue" | "created" | "error";

/** Svaret på et klikk med et verktøy. */
export interface ToolResult {
  status: ToolStatus;
  /** Eksisterende objekter som er valgt så langt. */
  selected: number[];
  /** Antall valg så langt, også punkter som først lages når verktøyet fullføres. */
  picks: number;
  created: number[];
  error: EngineError | null;
}

/** Objektet under pekeren. */
export interface Pick {
  id: number;
  point: boolean;
  /** Kan objektet dras? */
  draggable: boolean;
}

/** En fil i listen over nylig brukte. */
export interface RecentFile {
  path: string;
  name: string;
}

/** Tilstanden til dokumentet, til vindustittel og knapper. */
export interface DocumentState {
  /** `None` for et dokument som aldri er lagret. */
  name: string | null;
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
  /** Skiller dokumentet fra det forrige; nytt etter «Ny», «Åpne» og gjenoppretting. */
  generation: number;
  /** Nummeret på innholdet slik det er nå. */
  revision: number;
}

/** Svaret fra kalkulatoren: eksakt form og desimaltall. */
export interface CalcAnswer {
  inputLatex: string;
  exact: Value;
  decimal: Value;
  /**
   * Svaret slik motoren kan lese det igjen, likt på alle språk. Sendes tilbake blant de
   * tidligere svarene; visningstekstene (`… når …`) kan ikke tolkes.
   */
  reuse: string;
  /** Linjene når eksakte svar vises, og når desimaltall vises. */
  result: ResultLine[];
  decimalResult: ResultLine[];
  /** Forklaringen under en tom løsningsmengde. */
  note?: EngineError;
  /**
   * Svaret på de andre språkene når ordlyden er en annen der, så historikken i grensesnittet
   * følger språkvalget.
   */
  translations: CalcTranslation[];
}

/** Et svar fra kalkulatoren skrevet på språket `language`. */
export interface CalcTranslation {
  language: import("../i18n").Language;
  inputLatex: string;
  exact: Value;
  decimal: Value;
  result: ResultLine[];
  decimalResult: ResultLine[];
}

/** Svaret fra `calculate`. */
export type CalcResult =
  | { status: "ok"; answer: CalcAnswer }
  | ({ status: "error"; start: number; end: number } & EngineError);

/** Det algebrafeltet trenger å vite om et kjeglesnitt. */
export interface ConicInfo {
  /** `circle`, `ellipse`, `hyperbola`, `parabola` eller `degenerate`. */
  subtype: "circle" | "ellipse" | "hyperbola" | "parabola" | "degenerate";
  /** Likningen vises på generell form i stedet for standardform. */
  general: boolean;
}

/** Noe brukeren bør få vite om filene. Grensesnittet setter sammen teksten. */
export interface AppNotice {
  /**
   * `damaged` (flyttet til side), `partial` (noe kunne ikke leses; hele fila er kopiert),
   * `locked` (kunne ikke flyttes og blir ikke overskrevet) eller `newerFormat`.
   */
  kind: "damaged" | "partial" | "locked" | "newerFormat";
  file?: string;
  /** Navnet på den skadede kopien. */
  movedTo?: string;
  /** Filformatet til et dokument fra en nyere versjon. */
  version?: string;
}

/** Det en sletting fjernet. */
export interface DeleteReport {
  /** Objektet det ble bedt om å slette. */
  name: string;
  /** Objektene som bygde på det og forsvant med det. */
  dependents: string[];
  /** Innholdsnummeret etter slettingen, til `Session::undo_at`. */
  revision: number;
}

/** Raden en innsetting skal stå på, og teksten den får. */
export interface Substitution {
  row: number;
  source: string;
}

/** Merkene på listene spørreren har fra før; tom tekst betyr ingen. */
export interface Known {
  casRows?: string;
  tools?: string;
}

export interface Snapshot {
  objects: ObjectDto[];
  document: DocumentState;
  /** CAS-radene, eller ingenting når spørreren har dem. */
  casRows: CasRow[] | null;
  casStamp: string;
  /** Verktøyene brukeren har laget, eller ingenting når spørreren har dem. */
  tools: Shelves | null;
  toolsStamp: string;
}

/** Et objekt slik objektlisten i en visning viser det. */
export interface A11yObject {
  id: number;
  kind: ObjectKind;
  name: string;
  /** Hva objektet er, i vanlig språk. */
  description: string;
  color: string;
  /** Kan flyttes med piltastene. */
  movable: boolean;
  /** Koordinatene til et punkt, i planet eller rommet. */
  position: number[] | null;
  slider: Slider | null;
}

/** Innholdet i en visning for skjermleser og tastatur. */
export interface A11yView {
  /** Kort oppsummering av hele visningen. */
  summary: string;
  /** Avstanden mellom rutelinjene; ett steg med piltastene. */
  step: [number, number];
  objects: A11yObject[];
}

/** Valgene som lagres sammen med dokumentet. */
export interface DocSettings {
  rounding: Rounding;
  angleUnit: AngleUnit;
  labeling: Labeling;
  graphics: GraphicsSettings;
  graphics2: GraphicsSettings;
}

/**
 * Appens egne valg, felles for alle dokumenter. Felt som ikke er valgt, bestemmes av
 * grensesnittet.
 */
export interface AppSettings {
  language: import("../i18n").Language | null;
  theme: import("../theme").Theme | null;
  /** Skriftstørrelsen i grensesnittet, i piksler. */
  fontSize: number | null;
  /** Valgene nye dokumenter får. */
  defaults: DocSettings;
}

export interface PanelSize {
  id: string;
  size: number;
}

/** Delappen og panelene. */
export interface LayoutState {
  app: string;
  perspective: boolean;
  panels: PanelSize[];
}

/** Det grensesnittet trenger for å vise et dokument slik det ble lagret. */
export interface ViewState {
  /** Øker når innholdet byttes ut. Oppdateringer fra et tidligere dokument forkastes. */
  generation: number;
  settings: DocSettings;
  /** `None` for et dokument uten lagret oppsett. */
  layout: LayoutState | null;
  graphics: Bounds | null;
  graphics2: Bounds | null;
  camera: Orbit | null;
}

export interface ViewUpdate {
  generation?: number;
  layout?: LayoutState;
  graphics?: Bounds | null;
  graphics2?: Bounds | null;
  camera?: Orbit;
}

/** Kameraet slik 3D-visningen holder det. Vinkler i radianer. */
export interface Orbit {
  azimuth: number;
  elevation: number;
  half: number;
  center: [number, number, number];
}

export interface Rounding {
  mode: RoundingMode;
  /** Antall desimaler eller signifikante siffer. */
  digits: number;
}

export type RoundingMode = "decimals" | "significantFigures";

export type AngleUnit = "degrees" | "radians" | "standard";

/** Hvilke nye objekter som får etikett. */
export type Labeling = "automatic" | "pointsOnly" | "off";

export interface GraphicsSettings {
  viewport: Bounds;
  axesVisible: boolean;
  gridVisible: boolean;
  gridType: GridType;
  /** Tallmerker på aksene. */
  numbersVisible: boolean;
  /** Navn på aksene; tomt betyr ingen. */
  xLabel: string;
  yLabel: string;
  /** Aksene har samme målestokk. */
  lockRatio: boolean;
  /** Piksler per enhet loddrett delt på vannrett, når målestokken ikke er låst. */
  ratio: number;
  /** CSS-farge; tomt følger fargetemaet. */
  background: string;
  /** Utsnittet er tatt vare på og skal gjenopprettes. */
  viewportSaved: boolean;
}

/** Utsnittet av verdensplanet. */
export interface Bounds {
  xmin: number;
  xmax: number;
  ymin: number;
  ymax: number;
}

export type GridType = "major" | "majorAndMinor" | "isometric" | "polar";

/** Strekmønsteret. */
export type Dash = "auto" | "solid" | "dashed" | "dotted" | "dashDot";

/** Merket punkter tegnes med. */
export type PointStyle = "dot" | "ring" | "cross" | "square" | "diamond";

/** Hva etiketten viser. */
export type LabelContent = "name" | "nameAndValue" | "value" | "caption";

export interface ObjectProps {
  id: number;
  name: string;
  kind: ObjectKind;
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
  /** Er objektet et fritt tall med glider? */
  hasSlider: boolean;
  /** Vises glideren i grafikkfeltet? */
  sliderShown: boolean;
  trace: boolean;
  breakpoint: boolean;
  /** Uttrykkene bak en dynamisk farge: fargetonen, eller rødt, grønt og blått. Tom uten. */
  colorRule: string[];
}

/** Endringer. Felter som mangler, beholdes. Navn og definisjon gjelder bare ett objekt. */
export interface PropsPatch {
  name?: string;
  definition?: string;
  caption?: string;
  visible?: boolean;
  labelVisible?: boolean;
  labelContent?: LabelContent;
  color?: string;
  lineWidth?: number;
  dash?: Dash;
  pointStyle?: PointStyle;
  pointSize?: number;
  fillOpacity?: number;
  /** Tom tekst fjerner vilkåret. */
  condition?: string;
  layer?: number;
  fixed?: boolean;
  selectable?: boolean;
  sliderShown?: boolean;
  /** Hvor en glider som slås på, legges. */
  sliderAt?: [number, number];
  trace?: boolean;
  breakpoint?: boolean;
  /** Tom liste fjerner den dynamiske fargen. */
  colorRule?: string[];
}

export type PropsResult =
  | { status: "ok" }
  | { status: "error"; field: string; error: EngineError };

export type ExamEventKind = "started" | "focusLost" | "focusGained" | "closeAttempt" | "minimizeAttempt" | "pasteBlocked" | "restarted" | "ended" | "fileDialogOpened" | "fileDialogClosed" | "focusLostInDialog";

export interface ExamEvent {
  /** Millisekunder siden 1. januar 1970 (UTC). */
  at: number;
  kind: ExamEventKind;
}

/** Opptellingen av hendelsene. */
export interface ExamCounts {
  focusLosses: number;
  closeAttempts: number;
  minimizeAttempts: number;
  pasteBlocked: number;
  restarts: number;
  /** Hvor mange ganger en filvelger har vært framme, og til sammen hvor lenge. */
  fileDialogs: number;
  dialogSeconds: number;
  dialogFocusLosses: number;
}

/** Hva som er tillatt akkurat nå. Grensesnittet får reglene med statusen og viser det de sier. */
export interface ExamRules {
  /** Filer kan åpnes og leses inn, og listen over nylig brukte vises. */
  readFiles: boolean;
  /**
   * Tekst lagret utenfor dokumentet er framme: appens perspektiver, aksetitlene i
   * standardvalgene og verktøybiblioteket.
   */
  storedText: boolean;
  /** Dokumentet og vinduet kan lukkes. */
  close: boolean;
  /** Bare tekst kopiert inne i appen kan limes inn. */
  guardPaste: boolean;
}

export interface ExamStatus extends ExamCounts {
  active: boolean;
  started: number;
  now: number;
  blockPaste: boolean;
  /** Hva som er tillatt nå. */
  rules: ExamRules;
  /** Loggen fra en avsluttet eksamen kan hentes fram. Aldri mens en ny pågår. */
  log: boolean;
  /** Den loggen er verken lagret eller lukket. */
  logPending: boolean;
}

export interface ExamSummary extends ExamCounts {
  started: number;
  ended: number;
  events: ExamEvent[];
}

export interface ImageRequest {
  view: ViewId;
  viewport: Viewport;
  scale: number;
  transparent: boolean;
}

export type Align = "auto" | "left" | "center" | "right";

export interface CellDto {
  col: number;
  row: number;
  /** Råteksten, slik den står i formellinjen. */
  input: string;
  /** Teksten cellen viser. */
  text: string;
  /** `number`, `text`, `error` eller `empty`. */
  kind: "number" | "text" | "error" | "empty";
  bold: boolean;
  /** `left`, `center`, `right` eller `auto`. */
  align: Align;
}

export interface SheetView {
  /** Cellene med innhold i utsnittet. */
  cells: CellDto[];
  /** Antall rader og kolonner fra `A1` til siste celle med innhold. */
  usedRows: number;
  usedCols: number;
  /** `(kolonne, bredde)` for kolonner med annen bredde enn standard. */
  widths: [number, number][];
}

/** Svaret på en endring som kan avvises. */
export interface SheetReply {
  error: EngineError | null;
}

export const MODELS = ["linear", "polynomial2", "polynomial3", "polynomial4", "exponential", "power", "logarithmic", "logistic"] as const;
export type Model = (typeof MODELS)[number];

/** Et nøkkeltall; grensesnittet oversetter `key`. */
export interface StatRow {
  key: string;
  value: string;
}

export interface Bin {
  start: number;
  end: number;
  count: number;
}

export interface PlotLabels {
  low: string;
  high: string;
  median: string;
}

/** Ytterpunktene til punktene, slik aksene i spredningsplottet merkes. */
export interface AxisEnds {
  x0: string;
  x1: string;
  y0: string;
  y1: string;
}

export interface OneVariable {
  rows: StatRow[];
  /** Minimum, nedre kvartil, median, øvre kvartil og maksimum. */
  five: [number, number, number, number, number];
  bins: Bin[];
  /** Tallene under diagrammene: venstre og høyre ende av aksen, og medianen. */
  labels: PlotLabels;
}

export interface Regression {
  formula: Value;
  /** Forklaringsgraden R² som tekst; `?` når den er udefinert. */
  r2: string;
  points: [number, number][];
  /** Modellen over x-intervallet til punktene. */
  curve: [number, number][];
  ends: AxisEnds;
}

export type StatsReply<T> =
  | { status: "ok"; result: T }
  | { status: "error"; error: EngineError };

export interface FunctionColumn {
  id: number;
  name: string;
  /** Navnet på variabelen. */
  variable: string;
  color: string;
}

export interface TableRow {
  x: string;
  /** Én verdi per funksjon; `?` der den ikke er definert. */
  values: string[];
}

export interface Table {
  columns: FunctionColumn[];
  rows: TableRow[];
  /** Det var flere rader enn tabellen viser. */
  truncated: boolean;
}

export type TableReply =
  | { status: "ok"; table: Table }
  | { status: "error"; error: EngineError };

/** En liste med punkter skrevet rett ut, redigert som tabell. */
export interface ManualTable {
  id: number;
  name: string;
  rows: [string, string][];
}

export interface ManualReply {
  /** Listen punktene ligger i; `None` når tabellen er tom. */
  id: number | null;
  error: EngineError | null;
}

export interface NumberFields {
  values?: number[];
  error: EngineError | null;
}

/** Hvor et verktøy er lagret. */
export type ToolScope = "document" | "library";

export interface ToolPart {
  name: string;
  kind: ObjectKind;
}

/** Et verktøy slik grensesnittet viser det. */
export interface CustomTool {
  name: string;
  help: string;
  icon: string;
  inputs: ToolPart[];
  outputs: ToolPart[];
  /** `Navn(A, B)`. */
  signature: string;
}

export interface Shelves {
  document: CustomTool[];
  library: CustomTool[];
  /** Biblioteket er skjult fordi eksamensmodus er aktiv. */
  libraryHidden: boolean;
}

/** Et objekt brukeren kan velge som inndata. */
export interface Candidate {
  id: number;
  name: string;
  kind: ObjectKind;
  /** Objektet bygger ikke på noe annet. */
  free: boolean;
  proposed: boolean;
}

export interface NewTool {
  name: string;
  help?: string;
  icon?: string;
  inputs: number[];
  outputs: number[];
  /** Lagre også i appens bibliotek. */
  library?: boolean;
}

export type AnimationFormat = "gif" | "frames";

export interface AnimationRequest {
  view: ViewId;
  /** Utsnittet brukeren ser. */
  viewport: Viewport;
  /** Glideren, punktet eller det geometriske stedet som animeres. */
  object: number;
  from: number;
  to: number;
  frames: number;
  fps: number;
  /** Størrelsen på bildene i piksler. */
  width: number;
  height: number;
  format: AnimationFormat;
}

/** Et objekt som kan animeres. */
export interface Animatable {
  id: number;
  name: string;
  kind: ObjectKind;
  from: number;
  to: number;
  /** Verdien er en vinkel i radianer. */
  angle: boolean;
  /** Navnet på objektet som flyttes, når det er et annet (drivere til steder). */
  driver: string;
}

export interface Progress {
  done: number;
  total: number;
}

/** Svaret på `trace_info`. */
export interface TraceInfo {
  keep: boolean;
  /** Objektene som har et spor, og antall steg i det. */
  objects: [number, number][];
}

/** Ett steg i konstruksjonen. */
export interface ProtocolStep {
  /** Nummeret, fra 1. */
  nr: number;
  id: number;
  name: string;
  kind: ObjectKind;
  /** Definisjonen slik den skrives. */
  definition: string;
  latex: string;
  value: ResultLine | null;
  /** Verktøyet som lager et slikt objekt, til ikonet. */
  icon: string;
  breakpoint: boolean;
  visible: boolean;
}

export interface Protocol {
  steps: ProtocolStep[];
  /** Grafikkfeltet viser konstruksjonen til og med dette steget; `None` viser alt. */
  current: number | null;
}

/** Formatene forklaringen kan skrives i. */
export type ProtocolFormat = "markdown" | "html";

export interface Perspective {
  name: string;
  layout: LayoutState;
}

/** Hvor et perspektiv lagres. */
export type PerspectiveScope = "document" | "app";

export interface Perspectives {
  document: Perspective[];
  app: Perspective[];
}

/** Oppløsningen scenen lages med: grov mens noe dras eller animeres, fin når det står stille. */
export type Quality = "coarse" | "fine";

/** Et klikk i 3D-visningen med et verktøy valgt. */
export interface SpaceClick {
  tool: string;
  /** Objektet under pekeren. */
  object: number | null;
  /** Der pekerstrålen møter xy-planet. */
  ground: [number, number] | null;
  /** Verdensenheter per skjermpiksel der man klikket. */
  unitsPerPx: number;
}

/** Utseendet til et element i rommet. */
export interface Style3 {
  /** CSS-farge, eller navnet på en CSS-variabel (`--grid`) slik at temaet bestemmer fargen. */
  color: string;
  /** 0–1. */
  opacity: number;
  /** Vis bare strekene i nettet (`edges`). */
  wireframe: boolean;
  /** Strektykkelse i skjermpiksler. */
  width: number;
  dashed: boolean;
  /** Diameter for punkter, skriftstørrelse for tekst, i skjermpiksler. */
  pointSize: number;
}

export const MODES = ["left", "between", "right"] as const;
/** Hvilket intervall det spørres om. */
export type Mode = (typeof MODES)[number];

/** En av grensene i intervallet. */
export type BoundKey = "a" | "b";

/** Det brukeren har valgt og skrevet i panelet. Lagres i dokumentet. */
export interface Settings {
  distribution: Distribution;
  /** Parametrene per fordeling, slik at de huskes når man bytter. */
  params: Partial<Record<Distribution, Record<string, string>>>;
  mode: Mode;
  /** Nedre grense; tom tekst gir en passende standardverdi. */
  a: string;
  /** Øvre grense. */
  b: string;
  cumulative: boolean;
  normalApproximation: boolean;
  test: TestSettings;
}

/** En feil i ett felt. */
export interface FieldError extends EngineError {
  field: string;
}

/** En parameter slik den vises, med grensene til glideren. */
export interface Parameter {
  key: string;
  symbol: string;
  text: string;
  /** `None` når teksten ikke er et tall. */
  value: number | null;
  min: number;
  max: number;
  step: number;
}

/** En grense i intervallet. */
export interface Bound {
  /** `None` når grensen er uendelig. */
  value: number | null;
  text: string;
  /** Ett steg med piltastene. */
  step: number;
}

export interface Moments {
  mean: string;
  variance: string;
  deviation: string;
}

export interface Approximation {
  probability: number;
  text: string;
  mean: string;
  deviation: string;
  /** Er variansen stor nok (minst 5) til at tilnærmingen er rimelig? */
  reasonable: boolean;
}

export interface Outcome {
  a: Bound;
  b: Bound;
  /** F.eks. `P(2 ≤ X ≤ 5)`. */
  expression: string;
  probability: number;
  probabilityText: string;
  percentText: string;
  /** Grensene ble regnet ut fra en oppgitt sannsynlighet. */
  solved: boolean;
  /** Sannsynligheten kunne ikke treffes eksakt (diskrete fordelinger). */
  inexact: boolean;
  approximation: Approximation | null;
  /** Kommandoen som gir samme verdi i algebrafeltet; bare `P(X ≤ b)` har en. */
  command: string | null;
  chart: Chart;
}

export interface Computed {
  distribution: Distribution;
  discrete: boolean;
  params: Parameter[];
  moments: Moments | null;
  error: FieldError | null;
  result: Outcome | null;
}

export interface Bar {
  x: number;
  /** P(X = x) */
  p: number;
  /** P(X ≤ x) */
  c: number;
  pText: string;
  cText: string;
  /** Innenfor intervallet. */
  selected: boolean;
}

/** `[x, tetthet, kumulativ]`. */
export type Sample = [number, number, number];

export interface Chart {
  xMin: number;
  xMax: number;
  /** Øverste verdi på tetthetsaksen. Kumulative grafer går alltid til 1. */
  yMax: number;
  bars: Bar[];
  /** Avstanden mellom stolpene; større enn 1 når bare noen verdier vises. */
  stride: number;
  curve: Sample[];
  /** Delen av kurven innenfor intervallet. */
  shade: Sample[];
  /** Normaltilnærmingen til en diskret fordeling. */
  approximation: Sample[];
  /** Delestrekene på x-aksen, tetthetsaksen og den kumulative aksen. */
  xTicks: Tick[];
  yTicks: Tick[];
  cumulativeTicks: Tick[];
  /** Teksten under pekeren for hvert punkt i `curve`. */
  readouts: string[];
}

export interface Tick {
  value: number;
  label: string;
}

/** Valgene og feltene i testskjemaet. Lagres i dokumentet. */
export interface TestSettings {
  /** `zMean`, `tMean`, `proportion`, `welch`, `chiFit` eller `chiIndependence`. */
  kind: TestKind;
  fields: Record<string, string>;
  /** `two`, `less` eller `greater`. */
  alternative: "two" | "less" | "greater";
  /** Signifikansnivået. */
  alpha: string;
}

export interface Hypotheses {
  null: string;
  alternative: string;
}

export interface Quantity {
  symbol: string;
  text: string;
}

export interface ConfidenceInterval {
  parameter: string;
  /** F.eks. `95 %`. */
  level: string;
  low: number;
  high: number;
  text: string;
}

export interface TestOutcome {
  /** `z`, `t` eller `χ²`. */
  symbol: string;
  statistic: number;
  statisticText: string;
  df: string | null;
  pValue: number;
  pValueText: string;
  alpha: number;
  alphaText: string;
  /** Forkastes H₀ på dette nivået (p < α)? */
  reject: boolean;
  /** Hypotesene for testene av en parameter; kjikvadrattestene beskrives av grensesnittet. */
  hypotheses: Hypotheses | null;
  /** Størrelser regnet ut fra utvalget. */
  sample: Quantity[];
  interval: ConfidenceInterval | null;
  /** Forventede frekvenser i kjikvadrattestene. */
  expected: string[][] | null;
  /** Koder for forbehold: `smallExpected`, `smallProportion`, `scaledExpected`. */
  warnings: ("smallExpected" | "smallProportion" | "scaledExpected")[];
}

export interface TestReply {
  error: FieldError | null;
  result: TestOutcome | null;
}
