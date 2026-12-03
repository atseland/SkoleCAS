// Regnearket sett fra grensesnittet: kommandoene i crates/skolecas-api/src/sheet.rs og stats.rs,
// celleadresser og valgene som overlever at panelet skjules.
import { createSignal } from "solid-js";
import type { Done, EngineError, InputResult, Value } from "./api";
import { onNewDocument, onPendingEdits } from "./documentScope";
import { errorText, t, type Key } from "./i18n";
import nb from "./i18n/nb.json";
import { change } from "./state";
import { call } from "./transport";

export const COLS = 702;
export const ROWS = 9999;

export interface CellDto {
  col: number;
  row: number;
  input: string;
  text: string;
  kind: "number" | "text" | "error" | "empty";
  bold: boolean;
  align: "auto" | "left" | "center" | "right";
}

export interface SheetView {
  cells: CellDto[];
  usedRows: number;
  usedCols: number;
  widths: [number, number][];
}

export interface SheetReply {
  error: EngineError | null;
}

export type StatsReply<T> = { status: "ok"; result: T } | { status: "error"; error: EngineError };

export interface OneVariable {
  rows: { key: string; value: string }[];
  five: [number, number, number, number, number];
  bins: { start: number; end: number; count: number }[];
  /** Tallene under diagrammene, ferdig skrevet. */
  labels: { low: string; high: string; median: string };
}

export const MODELS = [
  "linear",
  "polynomial2",
  "polynomial3",
  "polynomial4",
  "exponential",
  "power",
  "logarithmic",
  "logistic",
] as const;
export type Model = (typeof MODELS)[number];

export interface Regression {
  formula: Value;
  r2: string;
  points: [number, number][];
  curve: [number, number][];
  /** Aksenes ytterpunkter, ferdig skrevet. */
  ends: { x0: string; x1: string; y0: string; y1: string };
}

export const sheetApi = {
  view: (row: number, rows: number, col: number, cols: number) =>
    call<SheetView>("sheet_view", { row, rows, col, cols }),
  set: (cell: string, text: string) => call<SheetReply>("sheet_set", { cell, text }),
  clear: (range: string) => call<SheetReply>("sheet_clear", { range }),
  copy: (range: string, inputs: boolean) => call<string>("sheet_copy", { range, inputs }),
  paste: (cell: string, text: string) => call<SheetReply>("sheet_paste", { cell, text }),
  copyPaste: (source: string, destination: string) =>
    call<SheetReply>("sheet_copy_paste", { source, destination }),
  fill: (source: string, down: boolean, count: number) =>
    call<SheetReply>("sheet_fill", { source, down, count }),
  structure: (rows: boolean, remove: boolean, at: number, count: number) =>
    call<SheetReply>("sheet_structure", { rows, delete: remove, at, count }),
  columnWidth: (col: number, width: number | null) =>
    call<SheetReply>("sheet_column_width", { col, width }),
  bold: (range: string, bold: boolean) => call<SheetReply>("sheet_bold", { range, bold }),
  makeList: (range: string, points: boolean) =>
    call<InputResult>("sheet_make_list", { range, points }),
  usePoints: (range: string) => call<SheetReply>("sheet_use_points", { range }),
  importCsv: (cell: string) =>
    call<Done & { notice?: EngineError | null }>("sheet_import_csv", { cell }),
  exportCsv: () => call<Done>("sheet_export_csv"),
  statsOne: (range: string) => call<StatsReply<OneVariable>>("stats_one", { range }),
  regression: (range: string, model: Model) =>
    call<StatsReply<Regression>>("stats_regression", { range, model }),
  toGraphics: (range: string, model: Model) =>
    call<StatsReply<number[]>>("stats_to_graphics", { range, model }),
};

/** Feil fra regnearket, statistikken og tabellen: oversettes ut fra koden når den er kjent. */
export function sheetErrorText(error: EngineError): string {
  const key = `sheet.error.${error.code}`;
  return key in nb ? t(key as Key, { name: error.name ?? "" }) : errorText(error);
}

export interface Pos {
  col: number;
  row: number;
}

/** `active` er cellen det skrives i; `end` er den andre enden av merkingen. */
export interface Selection {
  active: Pos;
  end: Pos;
}

export function columnName(col: number): string {
  let n = col + 1;
  let name = "";
  while (n > 0) {
    n -= 1;
    name = String.fromCharCode(65 + (n % 26)) + name;
    n = Math.floor(n / 26);
  }
  return name;
}

export const cellName = (p: Pos) => `${columnName(p.col)}${p.row + 1}`;

export function bounds({ active, end }: Selection) {
  return {
    left: Math.min(active.col, end.col),
    right: Math.max(active.col, end.col),
    top: Math.min(active.row, end.row),
    bottom: Math.max(active.row, end.row),
  };
}

export function rangeName(s: Selection): string {
  const b = bounds(s);
  const first = cellName({ col: b.left, row: b.top });
  const last = cellName({ col: b.right, row: b.bottom });
  return first === last ? first : `${first}:${last}`;
}

export function parseCell(text: string): Pos | undefined {
  const match = /^\$?([A-Z]{1,2})\$?([1-9]\d{0,3})$/.exec(text.trim().toUpperCase());
  if (!match) return undefined;
  const col = [...match[1]].reduce((n, c) => n * 26 + c.charCodeAt(0) - 64, 0) - 1;
  const row = Number(match[2]) - 1;
  return col < COLS && row < ROWS ? { col, row } : undefined;
}

export function parseSelection(text: string): Selection | undefined {
  const parts = text.split(":");
  if (parts.length > 2) return undefined;
  const active = parseCell(parts[0]);
  const end = parts.length > 1 ? parseCell(parts[1]) : active;
  return active && end ? { active, end } : undefined;
}

const A1: Pos = { col: 0, row: 0 };
export const [selection, setSelection] = createSignal<Selection>({ active: A1, end: A1 });
export const scrollMemory = { left: 0, top: 0 };

/** Statistikkdialogen som er åpen. */
export interface StatsRequest {
  range: string;
  mode: "one" | "two";
  /** --- flyt --- Delen av merkingen «Én variabel» åpner med. */
  part?: string;
}
export const [statsRequest, setStatsRequest] = createSignal<StatsRequest>();
export const [sheetProblem, setSheetProblem] = createSignal<string>();
/** Området der tall med desimalkomma nettopp ble satt inn som tekst. */
export const [commaRange, setCommaRange] = createSignal<string>();

let queue: Promise<unknown> = Promise.resolve();

/** Endringer sendes i rekkefølge, så rask skriving ikke bytter om på angrestegene. */
export function edit(send: () => Promise<SheetReply>, written?: string): Promise<unknown> {
  queue = queue.then(async () => {
    const reply = await change(send());
    if (!reply) return;
    setCommaRange(reply.error?.code === "decimalCommaCells" ? written : undefined);
    setSheetProblem(reply.error ? sheetErrorText(reply.error) : undefined);
  });
  return queue;
}

/** Ferdig når endringene som er sendt, er utført. */
export const settled = () => queue;

// --- flyt ---
/** Kjør `send` etter det som alt står i køen, så utklipp og endringer skjer i samme rekkefølge. */
export function inOrder<T>(send: () => Promise<T>): Promise<T> {
  const result = queue.then(send);
  queue = result.catch(() => undefined);
  return result;
}

onPendingEdits(settled);
onNewDocument(() => {
  setSelection({ active: A1, end: A1 });
  scrollMemory.left = 0;
  scrollMemory.top = 0;
  setStatsRequest(undefined);
  setSheetProblem(undefined);
  setCommaRange(undefined);
});
