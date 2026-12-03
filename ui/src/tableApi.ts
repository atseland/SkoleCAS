// Verditabellen: kommandoene i crates/skolecas-api/src/table.rs og valgene som overlever at
// panelet skjules.
import { createSignal } from "solid-js";
import type { EngineError } from "./api";
import { onNewDocument } from "./documentScope";
import { call } from "./transport";
import type { FunctionColumn, Table, TableReply, ManualTable } from "./generated/dto";
export type { FunctionColumn, Table, TableReply, ManualTable };

export type Point = [string, string];

export const tableApi = {
  functions: () => call<FunctionColumn[]>("table_functions"),
  /** Intervallet sendes slik det er skrevet; motoren leser tallene. */
  values: (ids: number[], start: string, end: string, step: string) =>
    call<TableReply>("table_values", { ids, start, end, step }),
  manual: () => call<ManualTable[]>("table_manual"),
  setManual: (id: number | null, rows: Point[]) =>
    call<{ id: number | null; error: EngineError | null }>("table_manual_set", { id, rows }),
};

export const [tableMode, setTableMode] = createSignal<"functions" | "points">("functions");
/** Funksjonene som er tatt ut av tabellen; nye funksjoner er med fra starten. */
export const [leftOut, setLeftOut] = createSignal<ReadonlySet<number>>(new Set<number>());
export const [tableInterval, setTableInterval] = createSignal({ start: "-5", end: "5", step: "1" });
/** Punktlisten den manuelle tabellen viser; `null` er en ny. */
export const [manualId, setManualId] = createSignal<number | null>(null);

// --- flyt --- Valgene viser til objekter i dokumentet.
onNewDocument(() => {
  setLeftOut(new Set<number>());
  setManualId(null);
  setTableInterval({ start: "-5", end: "5", step: "1" });
});
