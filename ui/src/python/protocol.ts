// Meldingene mellom hovedtråden og Python-workeren. Rammeverksfri, så mappen kan flyttes rett inn
// i SkoleCAS.
import type { Bounds, PythonSeriesItem } from "../generated/dto";

/** Delt minne for det som må gå synkront mens Python kjører: input() og avbrudd. */
export interface SharedBuffers {
  /** Int32Array(2): tilstand og lengde for svaret i `data`. */
  control: SharedArrayBuffer;
  /** Svaret som UTF-8. */
  data: SharedArrayBuffer;
  /** Int32Array(1) som Pyodide leser for å avbryte (verdien 2 betyr SIGINT). */
  interrupt: SharedArrayBuffer;
}

/** En av elevens andre filer: en modul (.py) eller data (.csv, .txt …). */
export interface UserFile {
  name: string;
  text: string;
}

/** En fil programmet lagde eller endret. Tekstfiler kommer som tekst, andre som bytes. */
export interface WrittenFile {
  name: string;
  text: string | null;
  bytes: Uint8Array | null;
}

export type ToWorker =
  | { type: "init"; baseUrl: string; shared: SharedBuffers | null }
  | { type: "run"; id: number; code: string; files: UserFile[] }
  /** Eleven stoppet kjøringen mens den ventet på pakker: koden skal ikke kjøres når de er lastet. */
  | { type: "cancel"; id: number };

/** En feil fra elevens kode, med linjenummer i koden når det finnes. */
export interface PyError {
  /** Python-typen, for eksempel `NameError`. */
  kind: string;
  /** Siste linje i Pythons melding, for eksempel «NameError: name 'x' is not defined». */
  message: string;
  /** Meldingen uten typenavn. */
  detail: string;
  /** Navnet feilen gjelder (NameError, AttributeError, ModuleNotFoundError), ellers null. */
  name: string | null;
  /** 1-basert linje i elevens kode. */
  line: number | null;
  /** Fila linjen står i, eller null for hovedprogrammet. */
  file: string | null;
  /** Antall steg i elevens kode som førte til feilen. */
  frames: number;
  /** Ferdig formatert traceback, bare med linjer fra elevens kode. */
  traceback: string;
}

/** Beskrivelsen av én figur fra matplotlib-backenden, til alt-tekst. Tall er avrundet. */
export interface FigureDescription {
  title: string | null;
  axes: {
    title: string | null;
    xlabel: string | null;
    ylabel: string | null;
    xlim: [number, number];
    ylim: [number, number];
    /** Akseskalaen («linear», «log» …) eller navnet på koordinatsystemet («polar» …). */
    xscale?: string;
    yscale?: string;
    /** Kurver fra plot(). */
    curves: number;
    /** Vannrette og loddrette hjelpelinjer (axhline, axvline). */
    guides: number;
    /** Punkter fra scatter(). */
    points: number;
    /** Søyler fra bar() og hist(). */
    bars: number;
    /** Sektorer fra pie(). */
    wedges: number;
    /** Navnene i forklaringen (label=…), høyst seks. */
    labels: string[];
    legend: boolean;
  }[];
}

/** Dataene i en figur, til «Send til grafikk»: linjer og punktsett fra plot() og scatter(), og aksenes utsnitt. */
export interface FigureData {
  series: PythonSeriesItem[];
  /** `xlim` og `ylim` til første akse. */
  view: Bounds | null;
}

/** Tick: [verdi på aksen, tekst slik matplotlib skrev den (kan være mathtext)]. */
export type LayoutTick = [number, string];

/** Én akse slik matplotlib har satt den opp. Koordinatene i `box` er i figurens piksler fra øverst til venstre;
 *  seriene står i dataenes koordinater. */
export interface LayoutAxes {
  box: [number, number, number, number];
  xlim: [number, number];
  ylim: [number, number];
  xscale: string;
  yscale: string;
  title: string | null;
  xlabel: string | null;
  ylabel: string | null;
  xticks: LayoutTick[];
  yticks: LayoutTick[];
  xminor: LayoutTick[];
  yminor: LayoutTick[];
  xoffset: string;
  yoffset: string;
  xtop: boolean;
  yright: boolean;
  xgrid: boolean;
  ygrid: boolean;
  spines: Record<"left" | "right" | "top" | "bottom", boolean>;
  lines: { name: string | null; points: ([number, number] | null)[] }[];
  scatters: {
    name: string | null;
    /** Gjennomsiktigheten Python satte (1 = ingen). */
    alpha: number;
    /** Kantbredden i punkt (0 uten kant); matplotlib tegner kanten i fyllfargen, så punktet blir så mye større. */
    edge: number;
    /** Falsk med fargekart eller ulike farger eller størrelser per punkt. */
    uniform: boolean;
    /** [x, y, størrelse i punkt²]. */
    points: [number, number, number][];
    marker: { vertices: [number, number][]; codes: number[] | null };
  }[];
  bars: { name: string | null; rects: [number, number, number, number][] }[];
  wedges: {
    center: [number, number];
    r: number;
    width: number | null;
    theta1: number;
    theta2: number;
  }[];
  texts: { x: number; y: number; text: string; ha: string; va: string }[];
  legend: { box: [number, number, number, number]; labels: string[] } | null;
}

/** Det «Lettlest» trenger for å tegne figuren på nytt: én akse, eller to (twinx) med felles x-akse. */
export interface FigureLayout {
  width: number;
  height: number;
  twin: boolean;
  /** Piksler per tomme; et punkt (1/72 tomme) er `dpi / 72` piksler. */
  dpi: number;
  axes: LayoutAxes[];
  /** Forklaringer som hører til figuren (`fig.legend`), ikke til en akse. */
  legends: NonNullable<LayoutAxes["legend"]>[];
}

export type FromWorker =
  | { type: "ready"; python: string }
  /** Pakkene som er lastet nå (bakgrunnslastingen og kjøringene legger til). */
  | { type: "packages"; loaded: string[] }
  | { type: "debug"; text: string }
  | { type: "fatal"; message: string }
  /** Kjøringen venter på disse pakkene; tom liste når ventingen er over. */
  | { type: "loading"; id: number; packages: string[] }
  | { type: "output"; id: number; stream: "stdout" | "stderr"; text: string }
  | {
      type: "figure";
      id: number;
      png: Uint8Array;
      width: number;
      height: number;
      description: FigureDescription | null;
      /** Linjene og punktsettene i figuren; `null` uten noen. */
      data: FigureData | null;
      /** Oppsettet til «Lettlest»; `null` for figurer som vises som originalen. */
      layout: FigureLayout | null;
      /** Linjen i elevens kode som kalte show(), eller 0 hvis den ikke er kjent. */
      line: number;
      /** Fila linjen står i; tom for hovedprogrammet. */
      file: string;
    }
  /** Tegnekommandoer fra turtle, som JSON (se skolepy_turtle.py og turtleScene.ts). */
  | { type: "turtle"; id: number; ops: string }
  | { type: "input"; id: number }
  | {
      type: "done";
      id: number;
      interrupted: boolean;
      /** Linjen som kjørte da eleven trykket Stopp. */
      stoppedAt: number | null;
      error: PyError | null;
      /** Filer programmet lagde eller endret i arbeidsmappen. */
      files: WrittenFile[];
    };

/** Tilstandene i kontrollfeltet til den delte kanalen. */
export const Slot = { Idle: 0, Waiting: 1, Answered: 2, Cancelled: 3 } as const;

/** Plass til ett svar fra eleven (UTF-8). Lengre svar kuttes. */
export const DATA_BYTES = 64 * 1024;
