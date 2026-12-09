// Universell utforming i grensesnittet: kunngjøringer til skjermleser, opplest matematikk,
// mønstre som skiller objekter uten farge, og brukerens ønske om mindre bevegelse.
// Alle beskrivelser lages i Rust (crates/skolecas-api/src/a11y.rs).
import { createEffect, createSignal, onCleanup, type Accessor } from "solid-js";
import type { DrawItem, DrawList, ViewId, Viewport } from "./api";
import { inMotion } from "./calm";
import { OBJECT_PALETTE } from "./generated/contract";
import { language, t } from "./i18n";
import { patterns, setPatterns } from "./choices";
import { call, logError, track } from "./transport";
import type { A11yObject, A11yView } from "./generated/dto";
export type { A11yObject, A11yView };

export type A11yViewId = ViewId | "graphics3d";

export const a11yApi = {
  view: (view: A11yViewId, viewport: Viewport) =>
    call<A11yView>("a11y_view", { view, viewport, language: language() }),
  describe: (ids: number[]) => call<string[]>("a11y_describe", { ids, language: language() }),
  speech: (texts: string[]) => call<string[]>("a11y_speech", { texts, language: language() }),
  /** Valg fra tastaturet; `app` er delappen, så valget i CAS gir samme rad som et klikk. */
  toolPick: <T>(app: string, tool: string, id: number, viewport: Viewport) =>
    call<T>("a11y_tool_pick", { app, tool, id, viewport }),
};

// Kunngjøringer.

/** Venter så lenge, så raske endringer leses som én melding. */
const ANNOUNCE_MS = 400;

const [announcement, setAnnouncement] = createSignal("");
export { announcement };

let queued: string[] = [];
let timer: ReturnType<typeof setTimeout> | undefined;

/** Les opp `message` høflig. Meldinger med samme `key` erstatter hverandre. */
export function announce(message: string) {
  if (!message || queued.at(-1) === message) return;
  // Bare de siste meldingene er interessante.
  queued = [...queued, message].slice(-3);
  clearTimeout(timer);
  timer = setTimeout(() => {
    const text = queued.join(" ");
    queued = [];
    // Samme tekst to ganger leses ikke opp uten at innholdet tømmes først.
    setAnnouncement("");
    requestAnimationFrame(() => setAnnouncement(text));
  }, ANNOUNCE_MS);
}

/** Beskriv objektene og les dem opp etter `lead`. */
export async function announceObjects(lead: string, ids: number[]) {
  if (ids.length === 0) return;
  try {
    const described = await a11yApi.describe(ids.slice(0, 3));
    const more = ids.length > 3 ? ` ${t("a11y.more", { count: ids.length - 3 })}` : "";
    announce(`${lead} ${described.join(". ")}.${more}`);
  } catch (reason) {
    // Handlingen er utført; bare opplesningen uteble, så det logges uten å avbryte brukeren.
    warned("Kunne ikke beskrive objektene:", reason);
  }
}

/** Noe som ikke er verdt å avbryte brukeren for: loggfør det. */
function warned(what: string, reason: unknown) {
  console.warn(what, reason);
  logError(`${what} ${String(reason)}`);
}

// Opplest matematikk.

const spoken = new Map<string, string>();
const MAX_SPOKEN = 500;
/** Et uttrykk som endres mens noe dras eller animeres, leses først når det har roet seg. */
const SPEECH_SETTLE_MS = 150;
let wanted = new Map<string, ((said: string) => void)[]>();
let scheduled = false;

async function flush() {
  scheduled = false;
  const batch = wanted;
  wanted = new Map();
  const lang = language();
  const texts = [...batch.keys()];
  if (texts.length === 0) return;
  try {
    const said = await a11yApi.speech(texts);
    texts.forEach((text, i) => {
      if (spoken.size >= MAX_SPOKEN) spoken.clear();
      spoken.set(`${lang} ${text}`, said[i]);
      batch.get(text)!.forEach((done) => done(said[i]));
    });
  } catch (reason) {
    // Formelen har fortsatt MathML.
    warned("Kunne ikke lage opplest matematikk:", reason);
  }
}

/** Uttrykket i `text` lest opp; `undefined` til svaret har kommet. Forespørslene samles. */
export function useSpeech(text: Accessor<string | undefined>): Accessor<string | undefined> {
  const [said, setSaid] = createSignal<string>();
  createEffect(() => {
    const source = text();
    const lang = language();
    if (!source) return setSaid(undefined);
    const found = spoken.get(`${lang} ${source}`);
    if (found !== undefined) return setSaid(found);
    // Det som er i bevegelse, leses opp når det står stille.
    if (inMotion()) return;
    let current = true;
    // Den utsatte hentingen regnes som underveis.
    const done = track();
    const settle = setTimeout(() => {
      const waiting = wanted.get(source) ?? [];
      waiting.push((value) => current && setSaid(value));
      wanted.set(source, waiting);
      if (!scheduled) {
        scheduled = true;
        queueMicrotask(() => void flush());
      }
      done();
    }, SPEECH_SETTLE_MS);
    onCleanup(() => {
      current = false;
      clearTimeout(settle);
      done();
    });
  });
  return said;
}

export const speak = async (text: string) => {
  try {
    return (await a11yApi.speech([text]))[0];
  } catch (reason) {
    warned("Kunne ikke lage opplest matematikk:", reason);
    return text;
  }
};

// Bevegelse.

const motion = window.matchMedia("(prefers-reduced-motion: reduce)");
const [reducedMotion, setReducedMotion] = createSignal(motion.matches);
motion.addEventListener("change", (e) => setReducedMotion(e.matches));
export { reducedMotion };

// Mønstre.

export { patterns, setPatterns };

/** Strekmønster og punktmerke for hver av fargene i paletten, i fargenes rekkefølge. */
const DASHES: (number[] | null)[] = [null, [9, 5], [2, 4], [12, 4, 2, 4], [16, 6], [5, 3, 5, 9]];
const SHAPES = ["dot", "square", "diamond", "ring", "cross", "triangle"] as const;

/** Nummeret til fargen i paletten, fra 0. */
export function paletteIndex(color: string): number | undefined {
  const found = (OBJECT_PALETTE as readonly string[]).indexOf(color);
  return found < 0 ? undefined : found;
}

/** Strekmønsteret og punktformen objektet får i grafikken, slik at merket i Utforsk viser det samme. */
export function patternOf(color: string): { dash: number[] | null; shape: (typeof SHAPES)[number] } {
  const index = patterns() ? paletteIndex(color) : undefined;
  if (index === undefined) return { dash: null, shape: "dot" };
  const shape = SHAPES[index] === "triangle" ? "ring" : SHAPES[index];
  return { dash: DASHES[index], shape };
}

/** Tegnelisten der objekter i ulike farger også har ulike mønstre, når brukeren har valgt det. */
export function patterned(list: DrawList): DrawList {
  if (!patterns()) return list;
  return {
    items: list.items.map((item): DrawItem => {
      if (!("style" in item) || !("object" in item) || item.object === null) return item;
      const index = paletteIndex(item.style.color);
      if (index === undefined) return item;
      if (item.type === "point") {
        const shape = SHAPES[index] === "triangle" ? "ring" : SHAPES[index];
        if (shape === "dot") return item;
        return { ...item, type: "marker", shape } as DrawItem;
      }
      if (item.type === "polyline" || item.type === "circle" || item.type === "polygon") {
        return { ...item, style: { ...item.style, dash: item.style.dash ?? DASHES[index] } };
      }
      return item;
    }),
  };
}
