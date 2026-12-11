// GENERERT fra Rust av crates/skolecas-api/tests/contract. Ikke rediger.
// Oppdater med: UPDATE_TS=1 cargo test -p skolecas-api --test contract
import type { Distribution, Language, Theme, ViewId } from "./contract";

export type { ViewId };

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

/** Hvilken akse et aksenavn hører til. */
export type AxisId = "x" | "y";

/** Ett primitivt tegneelement i verdenskoordinater. */
export type DrawItem =
  | { type: "polyline"; points: [number, number][]; style: Style; object: number | null }
  | { type: "point"; pos: [number, number]; style: Style; label: string | null; object: number | null; draggable: boolean }
  | { type: "text"; pos: [number, number]; text: string; style: Style; axis?: AxisId }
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

/** Svaret på `draw_list`: tegnelisten og det visningen trenger til utsnittet den gjelder. */
export interface GraphicsFrame extends DrawList {
  /** Desimalene koordinaten under pekeren vises med. */
  pointerDecimals: number;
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
  /**
   * Betingelsen som gjelder alle løsningene i `value`, når den er tatt ut av svaret og står
   * under det («gjelder når a ≥ 0»). `text` begynner med «når»; `latex` er bare betingelsene.
   */
  condition?: Value;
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

/** Hvor en animasjon er: verdien før den rundes til steget, og retningen. */
export interface SweepPhase {
  value: number;
  falling: boolean;
}

/**
 * Hvilken flate: planet (2D) eller rommet (3D). I kommandoen `set_surface` og i
 * `DocumentState`.
 */
export type SurfaceKind = "plane" | "space";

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
  /** Punktet er funnet numerisk, ikke eksakt: verdiene er avrundet. */
  approximate?: boolean;
  /** En funksjon det ikke ble funnet noen verdier for, så den har ingen graf. */
  noValues?: boolean;
  /**
   * En funksjon som nådde taket for dybde eller antall kall, så grafen ikke tegnes. Aldri
   * sann samtidig med `no_values`.
   */
  tooHeavy?: boolean;
  /** Forklaringen under en tom løsningsmengde. */
  note?: EngineError;
}

/** Svaret på en inntasting eller redigering. */
export type InputResult =
  | { status: "ok"; object: ObjectDto }
  | ({ status: "error"; start: number; end: number } & EngineError);

/** Knappen som ble brukt på en CAS-rad. */
export type CasMode = "exact" | "numeric" | "solve" | "factor" | "expand" | "derivative" | "integral" | "nSolve" | "keep";

/** Hvor godt utfallet av en CAS-rad er. */
export type CasStatus = "ok" | "error";

/** Hvordan en rad som både kan være en definisjon og en likning, leses. */
export type CasReading = "definition" | "equation" | "ask";

/** Lesingen av en rad som kan være både definisjon og likning. */
export interface CasInterpretation {
  reading: CasReading;
  /** Variabelen en likning løses i: navnet, eller parameteren til en funksjon. */
  variable: string;
}

/** Valget som er lagret for en CAS-rad som både kan være en definisjon og en likning. */
export type Interpretation = "definition" | "equation";

/** Tilbudet en rad får når den står på feil flate (to flater, `docs/to-flater.md`). */
export type RowOffer =
  | { type: "moveToSpace" }
  | { type: "rewrite"; text: string };

/** En nummerert rad i CAS-visningen. */
export interface CasRow {
  /** Radnummeret, fra 1. Brukes i `$n`. */
  row: number;
  input: string;
  mode: CasMode;
  inputLatex: string;
  /**
   * Inndataen skrevet som formel over svaret, for et likningssett (klamme med én likning per
   * linje) og for en sjekk (`a == 3`, vist med ≟; Q13). Andre rader viser bare tekstfeltet.
   */
  inputDisplay?: string;
  output: Value | null;
  /** Linjene som viser svaret. */
  result: ResultLine[];
  /**
   * Svaret kan skrives både eksakt og som desimaltall, og de to formene er ulike. Bare da viser
   * grensesnittet knappen som bytter form (`cas_flip`).
   */
  alternate?: boolean;
  status: CasStatus;
  error: EngineError | null;
  /**
   * Raden er en sammenligning av tall som er avgjort: sann eller usann. Grensesnittet skriver
   * svaret med ord på valgt språk; `result` har en nøytral tekst («true»/«false»).
   */
  boolean?: boolean;
  /** Raden vises som et objekt i grafikken. */
  shown: boolean;
  /**
   * Svaret er bare et tall, raden definerer ikke et navn og vises ikke i grafikken: det er
   * ingenting å vise, så grensesnittet skjuler øyet.
   */
  numberOnly?: boolean;
  /**
   * Navnet raden definerer for senere rader. En rad uten navn som viser et objekt med synlig
   * navnelapp i grafikken (`(1, 2)` blir `A`), definerer også navnet, og svaret står som
   * `A = (1, 2)` (`cas_names`).
   */
  defines?: string;
  /** Raden er en likning som er regnet ut uten å bli løst; grensesnittet merker den «Likning». */
  equation?: boolean;
  /**
   * Raden kan leses både som definisjon og som likning (`a = 3`); `None` for alle andre rader.
   * Grensesnittet viser lappen med et valg, og «Mente du:» når lesingen er uklar.
   */
  interpretation?: CasInterpretation;
  /** Forklaringen under svaret: hva en tom løsningsmengde betyr (brukes i utskriften). */
  note?: EngineError;
  /**
   * «Fra figuren: a = 1, b = 1»: navnene raden bruker som er hentet fra objektene i dokumentet,
   * med verdiene de har nå. Radlokale definisjoner og objekter raden selv har vist i grafikken,
   * er ikke med. En rad som viser til svaret på en annen med `$n`, arver merket.
   */
  fromFigure?: EngineError;
  /**
   * «Nye punkter: A = (0, 0), B = (4, 0)»: de frie punktene objektet raden viser er laget av,
   * når ingen rad viser dem selv. Et punkt står under den første raden som bruker det.
   */
  newPoints?: EngineError;
  /**
   * Raden er et objekt laget med verktøy eller en konstruksjonskommando (`c = Sirkel(A, B)`).
   * Grensesnittet viser inndataen med en fargeprikk og aldri merkelappen «Definisjon» eller
   * «Likning». Svarlinjene (`result`) er tomme, bortsett fra en sirkel: den svarer med
   * likningen sin, og de linjene vises.
   */
  figure?: boolean;
  /**
   * Id-en til objektet raden eier og viser i grafikken; `None` når raden ikke vises. Alle
   * radfunksjonene (glider, egenskaper, nytt navn, meny) finner objektet med den, også når
   * raden ikke har noe navn (`x^2 + y^2 = 9`).
   */
  object?: number;
  /**
   * Alt raden eier: `object` og det som hører med (sidene i en mangekant, frie punkter den
   * bygger på). Utskriften lister ikke disse objektene en gang til.
   */
  owns?: number[];
  /**
   * Gliderne raden bruker uten å eie dem (`a` i `f(x) := a x^2` etter «Lag glidere»). Hver
   * glider eies av sin egen rad, der den vises.
   */
  sliders?: number[];
  /**
   * Navnene som må bli glidere før raden kan vises (`a` i `f(x) := a x^2` uten `a`). Raden
   * spør eleven med «Lag glidere» i stedet for å lage dem ved Enter (brukerens valg S1).
   */
  undefinedNames?: string[];
  /**
   * Raden som definerer navnet denne raden gjelder: ett navn har én definisjon (R-a, brukerens
   * valg 2026-12-09, Q10). Satt når raden definerer et navn som alt er definert i en rad over
   * (`f(x) := …` etter `f(x) := …`; feilen «f er alt definert i rad n»), når `a = 5` er nektet
   * fordi `a` er definert over (feilen «a er definert i rad n …», Q13), og når `f(x) = 2` leses
   * som likning med den definerte f (merknaden «f er definert i rad n», H2). Grensesnittet viser
   * knappen som går til raden. Utledes hver gang, så det lagres ikke.
   */
  definedIn?: number;
  /**
   * Raden er nektet fordi `=` ikke svarer sann eller usann (Q13, brukerens valg 2026-12-09):
   * grensesnittet viser knappen «Sjekk i stedet om …», som gjør raden om til `lhs == rhs`
   * (`cas_check`). Utledes hver gang, så det lagres ikke.
   */
  canCheck?: boolean;
  /**
   * Raden hører til den andre flaten (2D eller 3D), og dette er det raden kan gjøres om til.
   * Utledes hver gang av feilen raden har, så det lagres ikke.
   */
  offer?: RowOffer;
  /**
   * Raden er et deloppgavemerke (`b)`, `docs/besvarelse.md` P3), og dette er bokstaven. Raden
   * vises som overskrift og har ikke svar; `note` sier fra når bokstaven alt står over i
   * loggen. Utledes av inndataen, så det lagres ikke.
   */
  subtask?: string;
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

/** Hva et verktøy spør om når klikkene er gjort. */
export type ValueKind = "length" | "angle" | "corners" | "factor" | "height" | "text";

/** Spørsmålet fra et verktøy som venter på en verdi. */
export interface ValueQuestion {
  kind: ValueKind;
  /** Det feltet foreslår. */
  initial: string;
}

/** Hva et klikk med et verktøy førte til. */
export type ToolStatus = "ignored" | "pending" | "needsValue" | "created" | "error";

/** Hva neste valg i et verktøy bør være. */
export type NextPick = "point" | "object" | "either";

/** Svaret på et klikk med et verktøy. */
export interface ToolResult {
  status: ToolStatus;
  /** Eksisterende objekter som er valgt så langt. */
  selected: number[];
  /** Navnene på `selected`, i samme rekkefølge, til hjelpepillen. */
  selectedNames: string[];
  /** Antall valg så langt, også punkter som først lages når verktøyet fullføres. */
  picks: number;
  /** Hva neste valg bør være, når verktøyet venter på mer og vet det. */
  next: NextPick | null;
  created: number[];
  error: EngineError | null;
  /** Spørsmålet når `status` er `ToolStatus::NeedsValue`. */
  asks: ValueQuestion | null;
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
  /**
   * Skiller innholdet på flaten fra det forrige; hver flate har sitt eget nummer, nytt etter
   * «Ny», «Åpne» og gjenoppretting.
   */
  generation: number;
  /**
   * Skiller dokumentet fra det forrige; nytt bare etter «Ny», «Åpne» og gjenoppretting, ikke
   * ved flatebytte. Grensesnittet nullstiller dokumenttilstanden når den endres.
   */
  documentGeneration: number;
  /** Nummeret på innholdet slik det er nå, på flaten som er valgt. */
  revision: number;
  /**
   * Flaten som er valgt (`set_surface`). `generation`, `revision`, `can_undo` og `can_redo`
   * gjelder den.
   */
  surface: SurfaceKind;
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
  language: Language;
  inputLatex: string;
  exact: Value;
  decimal: Value;
  result: ResultLine[];
  decimalResult: ResultLine[];
}

/** En utregning: det brukeren skrev og svaret. */
export interface CalcEntry {
  source: string;
  answer: CalcAnswer;
}

/** Svaret på `calc_run`. */
export type CalcRun =
  | { status: "ok"; answer: CalcAnswer; kept: number }
  | ({ status: "error"; start: number; end: number } & EngineError);

export type ConicSubtype = "circle" | "ellipse" | "hyperbola" | "parabola" | "degenerate";

/** Det algebrafeltet trenger å vite om et kjeglesnitt. */
export interface ConicInfo {
  subtype: ConicSubtype;
  /** Likningen vises på generell form i stedet for standardform. */
  general: boolean;
}

/** Hva som er galt med en fil. */
export type NoticeKind = "damaged" | "partial" | "locked" | "newerFormat";

/** Noe brukeren bør få vite om filene. Grensesnittet setter sammen teksten. */
export interface AppNotice {
  kind: NoticeKind;
  file?: string;
  /** Navnet på den skadede kopien. */
  movedTo?: string;
  /** Filformatet til et dokument fra en nyere versjon. */
  version?: string;
}

/** Svaret på en filkommando. */
export interface Done {
  /** `false` når brukeren avbrøt filvelgeren. */
  done: boolean;
}

/** Svaret på en CSV-import. */
export interface CsvImport {
  /** `false` når brukeren avbrøt filvelgeren. */
  done: boolean;
  /** Det brukeren bør få vite om innholdet som ble lest inn. */
  notice?: EngineError;
}

/** Python-programmet i den valgte oppgaven. Tom tekst når oppgaven ikke har Python. */
export interface PythonCode {
  text: string;
}

/** Svaret på `python_open_file`. */
export interface PythonOpened {
  /** `true` når brukeren avbrøt filvelgeren; da er `name` og `text` tomme. */
  cancelled: boolean;
  name: string;
  text: string;
}

export type SeriesKind = "line" | "points";

/** En serie fra plottet. */
export interface PythonSeriesItem {
  /** `label=` fra matplotlib, eller tom. */
  name: string;
  kind: SeriesKind;
  /**
   * Punktene i rekkefølge. `null` er et brudd i linjen (NaN eller uendelig i matplotlib); en
   * `line`-serie får da flere deler. Ved `points` hoppes brudd over.
   */
  points: ([number, number] | null)[];
}

/** Det Python sender til grafikken. */
export interface PythonSeries {
  series: PythonSeriesItem[];
  /** Plottets `xlim` og `ylim`; blir grafikkutsnittet. */
  view?: Bounds;
}

/** En serie som hadde flere punkter enn taket. */
export interface PythonThinned {
  /** Navnet på punktlisten. */
  name: string;
  /** Antall punkter Python sendte (endelige). */
  from: number;
  /** Antall punkter som ble igjen. */
  to: number;
}

/** Svaret på `python_to_graphics`. */
export interface PythonSent {
  /** Nye objekter: punktlistene og polylinjene, i rekkefølgen de ble laget. */
  created: string[];
  /** Punktlister som fantes fra før og fikk nye punkter. */
  updated: string[];
  thinned: PythonThinned[];
  /** Id-ene til objektene som ble laget eller endret. */
  ids: number[];
  /**
   * Utsnittet som ble satt. `null` når Python ikke sendte ett, eller det ikke var gyldig
   * (grensene må være endelige, med min under maks). Grensesnittet viser det det får her.
   */
  view: Bounds | null;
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
  objects?: string;
  casRows?: string;
  subtasks?: string;
  tools?: string;
}

/** Én oppgave i fanelisten. */
export interface Task {
  id: number;
  name: string;
  /** Oppgaven har ikke noe innhold; den kan slettes uten å spørre. */
  empty: boolean;
  /**
   * Deloppgavene som mangler tekstsvar (K9), i rekkefølgen de står; fanen får en prikk når
   * listen ikke er tom. Regnes også for parkerte oppgaver.
   */
  missing: string[];
}

/** Oppgavene i fanerekkefølge og hvilken som er valgt. */
export interface TaskList {
  tasks: Task[];
  active: number;
  /** Navnet på oppgaven `task_restore` gir tilbake, når det er en. */
  restorable: string | null;
}

/** En rad i en deloppgave. */
export interface SubtaskRow {
  surface: SurfaceKind;
  /** Radnummeret i loggen på flaten, fra 1. */
  row: number;
}

/** En deloppgave: bokstaven og radene som hører til den, 2D-radene før 3D-radene. */
export interface Subtask {
  /** `None` for radene før første merke. */
  letter: string | null;
  rows: SubtaskRow[];
}

/** Deloppgavene i oppgaven og neste ledige merke, for grensesnittet. */
export interface Subtasks {
  groups: Subtask[];
  /** Merket Alt+D setter inn (`"d"`), eller `None` når z er brukt. */
  next: string | null;
}

/** En rad i besvarelsen. */
export interface AnswerRow {
  surface: SurfaceKind;
  /** Raden er med (●) eller ute (○): elevens valg, ellers regelen. */
  included: boolean;
  /** Raden slik CAS-loggen viser den. */
  row: CasRow;
}

/** En deloppgave i besvarelsen. */
export interface AnswerSection {
  /** `None` for radene før første merke; de står først, uten overskrift og uten svarfelt. */
  letter: string | null;
  /** 2D-radene først, så 3D-radene. */
  rows: AnswerRow[];
  /** Elevens tekstsvar; tomt når det ikke er skrevet. `None` for radene uten bokstav. */
  answer: string | null;
  /** Deloppgaven har bokstav og mangler tekstsvar (K9). */
  missing: boolean;
  /** Radene som er med, lager noe som kan tegnes i 2D, så deloppgaven har en figur. */
  figure: boolean;
}

/** Et svar til en bokstav som ikke har noe merke lenger: «Svar uten deloppgave (b)» (P4). */
export interface OrphanAnswer {
  letter: string;
  text: string;
}

/** Besvarelsen til den valgte oppgaven. */
export interface AnswerView {
  sections: AnswerSection[];
  /** Svar uten merke, etter bokstav. */
  orphans: OrphanAnswer[];
  /** Bokstavene som mangler tekstsvar, i rekkefølgen deloppgavene står. */
  missing: string[];
}

/** Figuren til en deloppgave. */
export interface Figure {
  /** Bildet; `None` når deloppgaven ikke har noe å tegne. */
  svg: string | null;
  /** Utsnittet som er tegnet, tilpasset bildets sideforhold. */
  bounds: Bounds;
  /** Eleven har valgt utsnittet; ellers er det tilpasset objektene. */
  adjusted: boolean;
}

/** Toppteksten på hver side (K11). */
export interface DeliveryHeader {
  candidate: string;
  subject: string;
  date: string;
}

/** En CAS-rad i PDF-en. */
export interface DeliveryRow {
  surface: SurfaceKind;
  /** Raden slik CAS-loggen viser den. */
  row: CasRow;
}

/** En deloppgave i PDF-en. */
export interface DeliverySection {
  /** `None` for radene før første merke. */
  letter: string | null;
  /** Radene som er med (●), 2D før 3D. */
  rows: DeliveryRow[];
  /**
   * Elevens svar; `None` for radene uten bokstav. Tomt eller bare mellomrom gir «(ikke
   * besvart)» (K9), se `missing`.
   */
  answer: string | null;
  missing: boolean;
  /** Figuren som SVG, `FIGURE_W` × `FIGURE_H`; `None` når deloppgaven ikke har noe å tegne. */
  figure: string | null;
}

/** En oppgave i PDF-en. */
export interface DeliveryTask {
  name: string;
  sections: DeliverySection[];
  /** Svar uten merke (P4); de kommer med, merket. */
  orphans: OrphanAnswer[];
  /** Hele CAS-loggen, også rader som er ute (○), 2D før 3D. Tom når loggen ikke legges ved. */
  log: DeliveryRow[];
}

/** Alt PDF-en og forhåndsvisningen viser. */
export interface DeliveryView {
  /**
   * Innholdet visningen er laget av (`Host::document_revision`). `export_pdf` avviser en
   * utskrift av en eldre visning.
   */
  revision: string;
  header: DeliveryHeader;
  casLogAttached: boolean;
  tasks: DeliveryTask[];
}

/** Objektene: hele lista, eller det som er endret siden merket spørreren oppga. */
export type ObjectList =
  | { kind: "all"; items: ObjectDto[] }
  | { kind: "changes"; changed: ObjectDto[]; removed: number[]; order: number[] | null };

/** En rad og plassen den står på i lista, fra 0. */
export interface CasRowAt {
  index: number;
  row: CasRow;
}

/** CAS-radene: hele lista, eller det som er endret siden merket spørreren oppga. */
export type CasRowList =
  | { kind: "all"; items: CasRow[] }
  | { kind: "changes"; len: number; changed: CasRowAt[] };

export interface Snapshot {
  objects: ObjectList;
  objectsStamp: string;
  document: DocumentState;
  /** Oppgavene i dokumentet, til fanene. */
  tasks: TaskList;
  casRows: CasRowList;
  casStamp: string;
  /**
   * Deloppgavene i den valgte oppgaven og neste ledige merke (P3), eller ingenting når
   * spørreren har dem.
   */
  subtasks: Subtasks | null;
  subtasksStamp: string;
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
  /** Om tallsvar i CAS-radene står eksakt eller som desimaltall. */
  answerForm: AnswerForm;
  angleUnit: AngleUnit;
  labeling: Labeling;
  graphics: GraphicsSettings;
  graphics2: GraphicsSettings;
}

/** Hvordan editoren og utskriften ligger i forhold til hverandre. */
export type PythonLayout = "auto" | "side" | "stacked";

/** Hvor mye av kjøringen som leses opp. */
export type PythonVerbosity = "all" | "summary" | "status";

/** Hvordan figurer fra Python (matplotlib) vises. */
export type PythonFigures = "asPython" | "readable";

/** Visningsvalgene i Python-delappen. De gjelder appen, ikke dokumentet. */
export interface PythonSettings {
  /** Forslag mens man skriver. */
  completion: boolean;
  /** Også nøkkelord blant forslagene. */
  completionKeywords: boolean;
  /** Feilsjekk mens man skriver. */
  liveCheck: boolean;
  /** Bryt lange linjer. */
  wrap: boolean;
  layout: PythonLayout;
  verbosity: PythonVerbosity;
  /** En av `PYTHON_FONT_SIZES`. */
  fontSize: number;
  /** Skriftstørrelsen i storskjerm, en av `PYTHON_FONT_SIZES`. */
  fontSizeLarge: number;
  /** Mellom 25 og 75. */
  split: number;
}

export interface AppSettings {
  language: Language | null;
  theme: Theme | null;
  /** Skriftstørrelsen i grensesnittet, i piksler. */
  fontSize: number | null;
  /** Valgene nye dokumenter får. */
  defaults: DocSettings;
  /** Visningsvalgene i Python-delappen. */
  python: PythonSettings;
  /**
   * Id-er (se `app_ids`) på arbeidsområder som er skjult i toppfeltet. Minst ett er alltid
   * synlig.
   */
  hiddenApps: string[];
  /** Lesemodus for dysleksi. */
  dyslexia: boolean;
  /**
   * Storskjerm: stor tekst og tykke streker for tavle og prosjektor. Gjelder hele appen og er
   * eneste kilde; Python-delappen leser den også.
   */
  largeScreen: boolean;
  /** Hvordan figurer fra Python vises. */
  pythonFigures: PythonFigures;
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

/** Svaret på `Session::set_view_state`. */
export interface ViewAck {
  /** Utsnittet gjaldt dokumentet som er åpent; `false` når motoren har byttet innhold. */
  accepted: boolean;
  /** Utsnittet fikk punkter på grafer til å vise noe annet: innholdet må hentes på nytt. */
  refresh: boolean;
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

/**
 * Hvordan et tallsvar i en CAS-rad skrives. Motoren regner alltid eksakt; valget gjelder bare
 * visningen.
 */
export type AnswerForm = "exact" | "decimal";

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

/** Endringer av objekter. Felter som mangler, beholdes. Navn og definisjon gjelder bare ett objekt. */
export interface ObjectPatch {
  name?: string;
  definition?: string;
  caption?: string;
  visible?: boolean;
  /** Vis verdien eksakt. */
  exact?: boolean;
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
  sliderMin?: number;
  sliderMax?: number;
  sliderStep?: number;
  sliderShown?: boolean;
  /** Hvor en glider som slås på, legges. */
  sliderAt?: [number, number];
  trace?: boolean;
  breakpoint?: boolean;
  /** Tom liste fjerner den dynamiske fargen. */
  colorRule?: string[];
  /** En ny definisjon lager glidere for navn som ikke er definert, i stedet for å avvises. */
  createSliders?: boolean;
}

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

/** Hva en celle inneholder. */
export type CellKind = "number" | "text" | "error" | "empty";

export interface CellDto {
  col: number;
  row: number;
  /** Råteksten, slik den står i formellinjen. */
  input: string;
  /** Teksten cellen viser. */
  text: string;
  kind: CellKind;
  bold: boolean;
  /** `left`, `center`, `right` eller `auto`. */
  align: Align;
}

/** En celle, 0-basert. */
export interface Pos {
  col: number;
  row: number;
}

/** En merking: cellen det skrives i, og den andre enden. */
export interface Selection {
  active: Pos;
  end: Pos;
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

export const REGRESSION_MODELS = ["proportional", "linear", "inverseProportional", "polynomial", "power", "exponential", "logarithmic", "logistic", "sine", "custom"] as const;
/** Modellene, i rekkefølgen visningen viser dem (docs/regresjon.md, Q10). */
export type RegressionModel = (typeof REGRESSION_MODELS)[number];

/**
 * Valgene som gjelder modellene: graden til polynomet, formen på eksponentialmodellen og den
 * egne modellen slik eleven skrev den.
 */
export interface RegressionOptions {
  degree: number;
  /** `a·e^(kx)` i stedet for `a·b^x`. */
  natural: boolean;
  custom: string;
}

/** Én modell tilpasset dataene. */
export interface ModelFit {
  kind: RegressionModel;
  /** Kommandoen raden får, på språket i grensesnittet: `RegLin(data)`. */
  command: string;
  /** Modellen er tilpasset dataene, så den kan forhåndsvises og brukes. */
  fitted: boolean;
  /**
   * Forklaringsgraden; `None` når modellen ikke er tilpasset, og når den er det, men R² ikke er
   * definert (alle y-verdiene er like og modellen treffer dem ikke).
   */
  rSquared: number | null;
  /**
   * Hvorfor modellen ikke passer dataene. `None` sammen med `fitted: false` betyr at den egne
   * modellen ikke er skrevet ennå.
   */
  error: EngineError | null;
}

export interface RegressionDataReply {
  /** Listen dataene ligger i; `None` når tabellen ennå er tom. */
  id: number | null;
  error: EngineError | null;
}

export type RegressionModelsReply =
  | { status: "ok"; models: ModelFit[] }
  | { status: "error"; error: EngineError };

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

/** Svaret på en import av verktøy; `added` og `skipped` mangler når brukeren avbrøt. */
export interface ToolImport {
  done: boolean;
  added?: string[];
  skipped?: number;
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

/** Et punkt eller en vektor i rommet: `[x, y, z]`. */
export type Vec3 = [number, number, number];

/** Boksen scenen er klippet mot. */
export interface ViewBox {
  min: Vec3;
  max: Vec3;
}

/**
 * Et element i scenen slik visningen får det (`Item3` med tabellene pakket).
 * Tabellene er base64 av `f32` og `u32`, minste byte først.
 */
export type Item3 =
  | { type: "mesh"; positions: string; normals: string; indices: string; edges: string; style: Style3; object: number | null }
  | { type: "polyline"; points: string; style: Style3; object: number | null }
  | { type: "point"; pos: [number, number, number]; style: Style3; label: string | null; object: number | null; draggable: boolean }
  | { type: "label"; pos: [number, number, number]; text: string; style: Style3; object: number | null };

/** Svaret på `scene3`. */
export interface Scene {
  view: ViewBox;
  items: Item3[];
}

/** Feltet det skrives i. */
export type Field = "algebra" | "cas" | "calculator" | "sheet";

export const CATEGORIES = ["algebra", "functions", "geometry", "space", "statistics", "probability", "sheet", "cas", "lists", "text", "python"] as const;
export type Category = (typeof CATEGORIES)[number];

export interface HelpSignature {
  label: string;
  fields: Field[];
}

export interface Example {
  /** Nummeret til eksempelet i oppføringen. */
  index: number;
  line: string;
  /** Linjene i algebrafeltet som lager objektene eksempelet bruker. */
  setup: string[];
  fields: Field[];
}

export interface Help {
  /** Det norske navnet; nøkkelen til oppføringen. */
  id: string;
  /** Navnet på grensesnittets språk. */
  name: string;
  aliases: string[];
  category: Category;
  description: string;
  signatures: HelpSignature[];
  examples: Example[];
}

/** En del av listen i hjelpen som står for seg, utenom kategoriene. */
export type HelpGroup = "common" | "constants";

export interface HelpItem {
  id: string;
  name: string;
  category: Category;
  description: string;
  group?: HelpGroup;
}

/** Et eksempel gjort klart til å settes inn. */
export interface PreparedExample {
  line: string;
  field: Field;
  /** Linjene som ble lagt til i dokumentet. */
  added: string[];
}

/** Alt motoren ikke vet om feltet. */
export interface CompletionContext {
  field?: Field;
  language?: Language;
  /** Navn brukeren nylig har valgt, det siste først. */
  recent?: string[];
  /** Brukeren ba om listen (Ctrl/Cmd+mellomrom). */
  force?: boolean;
}

export type SuggestionKind = "command" | "function" | "constant" | "object" | "tool";

export interface CompletionSuggestion {
  /** Navnet som huskes som nylig brukt. */
  id: string;
  kind: SuggestionKind;
  /** Det som vises: signaturen, eller navnet på et objekt. */
  label: string;
  description: string;
  /** Teksten som settes inn i stedet for `Completion::from`..`Completion::to`. */
  insert: string;
  /** Plassholderne i `insert`, i UTF-16 fra starten av den. */
  placeholders: [number, number][];
  /** Hvor markøren skal stå i `insert` når det ikke er noen plassholdere. */
  caret: number;
  /** Objektets type, når forslaget er et objekt. */
  objectKind: ObjectKind | null;
}

export interface SignatureHint {
  name: string;
  label: string;
  /** Plassen til hver parameter i `label`. */
  params: [number, number][];
  /** Parameteren markøren står i. */
  active: number;
  description: string;
  /** Antall andre signaturer for kommandoen i dette feltet. */
  others: number;
}

export interface Completion {
  /** Ordet som erstattes, i UTF-16. */
  from: number;
  to: number;
  suggestions: CompletionSuggestion[];
  signature: SignatureHint | null;
}

export interface CommandAt {
  name: string;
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

export const TESTS = ["zMean", "tMean", "proportion", "welch", "chiFit", "chiIndependence"] as const;
/** Testene skjemaet har. */
export type TestKind = (typeof TESTS)[number];

export const TEST_SIDES = ["two", "less", "greater"] as const;
/** Siden den alternative hypotesen går til. */
export type TestSide = (typeof TEST_SIDES)[number];

/** Et forbehold om resultatet. */
export type TestWarning = "smallExpected" | "smallProportion" | "scaledExpected";

/** Valgene og feltene i testskjemaet. Lagres i dokumentet. */
export interface TestSettings {
  /** En `TestKind`. */
  kind: TestKind;
  fields: Record<string, string>;
  /** En `TestSide`. */
  alternative: TestSide;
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
  warnings: TestWarning[];
}

export interface TestReply {
  error: FieldError | null;
  result: TestOutcome | null;
}
