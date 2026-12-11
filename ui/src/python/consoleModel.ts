// Innholdet i resultatfeltet: en liste av elementer i den rekkefølgen de kom. Hendelser fra Python
// samles og tegnes høyst én gang per bilde, så et program som skriver mye ikke låser grensesnittet.
import { createSignal } from "solid-js";
import type { FigureData, FigureDescription, FigureLayout, PyError } from "./runner";
import type { TurtleScene } from "./turtleScene";

export type Chunk =
  | { kind: "stdout" | "stderr"; text: string }
  /** Elevens svar på input(). */
  | { kind: "answer"; text: string }
  /** Plott; `png` brukes til Kopier og Lagre, `alt` er beskrivelsen fra backenden, `data` linjene og punktsettene til «Send til grafikk». */
  | {
      kind: "figure";
      url: string;
      png: Blob;
      width: number;
      height: number;
      n: number;
      alt: string;
      data: FigureData | null;
      /** Aksene og seriene slik matplotlib har dem; «Lettlest» tegnes av dette. */
      layout: FigureLayout | null;
      /** Titler og tellinger fra backenden; «Lettlest» tegner titlene og forklaringen etter dem. */
      description: FigureDescription | null;
      /** Linjen og fila som kalte show(); linjen er 0 når den ikke er kjent. */
      line: number;
      file: string;
    }
  /** Tegningen fra turtle; scenen fylles mens programmet kjører. */
  | { kind: "turtle"; scene: TurtleScene; n: number }
  /** En fil programmet lagde eller endret; den kan lastes ned. Den lagres ikke i dokumentet. */
  | { kind: "file"; name: string; changed: boolean; bytes: Uint8Array }
  /** Feilkortet; `source` er linjen i koden slik den var da programmet kjørte. */
  | { kind: "error"; error: PyError; source: string | null }
  /** Sluttlinjen. */
  | { kind: "end"; status: "done" | "stopped"; seconds: number; line: number | null }
  | { kind: "truncated" };

/** Mest tekst som holdes i resultatfeltet. Eldre utskrift fjernes. */
const MAX_CHARS = 200_000;

const textOf = (c: Chunk) =>
  c.kind === "stdout" || c.kind === "stderr" || c.kind === "answer" ? c.text : "";

export function createConsole() {
  const [chunks, setChunks] = createSignal<Chunk[]>([]);
  /** Lista som sist ble satt. Leses i stedet for `chunks()` rett etter en `flush`, som ikke må vente på visningen. */
  let current: Chunk[] = [];
  let queued: Chunk[] = [];
  let frame = 0;

  function show(next: Chunk[]) {
    current = next;
    setChunks(next);
  }

  function flush() {
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
    if (queued.length === 0) return;
    const next = current.slice();
    for (const chunk of queued) {
      const last = next.at(-1);
      if ((chunk.kind === "stdout" || chunk.kind === "stderr") && last?.kind === chunk.kind)
        next[next.length - 1] = { kind: chunk.kind, text: last.text + chunk.text };
      else next.push(chunk);
    }
    queued = [];
    let chars = next.reduce((sum, c) => sum + textOf(c).length, 0);
    let dropped = false;
    while (chars > MAX_CHARS && next.length > 1) {
      const first = next.shift();
      if (!first) break;
      chars -= textOf(first).length;
      if (first.kind === "figure") URL.revokeObjectURL(first.url);
      dropped = true;
    }
    if (dropped && next[0]?.kind !== "truncated") next.unshift({ kind: "truncated" });
    show(next);
  }

  function push(chunk: Chunk) {
    queued.push(chunk);
    if (!frame) frame = requestAnimationFrame(flush);
  }

  function clear() {
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
    queued = [];
    for (const c of current) if (c.kind === "figure") URL.revokeObjectURL(c.url);
    show([]);
  }

  /** Siste linje med utskrift: ledeteksten når programmet venter på input(). */
  function lastLine() {
    flush();
    const last = current.at(-1);
    return last?.kind === "stdout" ? (last.text.split("\n").pop() ?? "").trim() : "";
  }

  return { chunks, push, clear, flush, lastLine };
}
