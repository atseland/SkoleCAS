// Universell utforming i grensesnittet: kunngjøringer til skjermleser, opplest matematikk,
// mønstre som skiller objekter uten farge, og brukerens ønske om mindre bevegelse.
// Alle beskrivelser lages i Rust (crates/skolecas-api/src/a11y.rs).
import { createEffect, createMemo, createRoot, createSignal, type Accessor } from "solid-js";
import type { DrawItem, DrawList, ViewId, Viewport } from "./api";
import { inMotion } from "./calm";
import { OBJECT_PALETTE } from "./generated/contract";
import type { ObjectKind } from "./generated/dto";
import { onNewDocument } from "./documentScope";
import { objects } from "./state";
import { language, t } from "./i18n";
import { patterns, setPatterns } from "./choices";
import { call, logError, track } from "./transport";
import type { A11yObject, A11yView } from "./generated/dto";
export type { A11yObject, A11yView };

export type A11yViewId = ViewId | "graphics3d";

export const a11yApi = {
  // Visningen hører til en flate; utsatte hentinger (timere) skal ikke følge den som vises nå.
  view: (view: A11yViewId, viewport: Viewport) =>
    call<A11yView>("a11y_view", {
      view,
      viewport,
      language: language(),
      surface: view === "graphics3d" ? "space" : "plane",
    }),
  describe: (ids: number[]) => call<string[]>("a11y_describe", { ids, language: language() }),
  speech: (texts: string[]) => call<string[]>("a11y_speech", { texts, language: language() }),
  /** Valg fra tastaturet; `app` er delappen, så valget i CAS gir samme rad som et klikk. */
  toolPick: <T>(app: string, tool: string, id: number, viewport: Viewport) =>
    call<T>("a11y_tool_pick", {
      app,
      tool,
      id,
      viewport,
      surface: app === "threeD" ? "space" : "plane",
    }),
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
/** Uttrykkene som venter på neste samlede kall, med hvem som venter på hvert. */
let wanted = new Map<string, Set<(said: string) => void>>();
/** Tidtakeren for neste samlede kall, og løftet om at det regnes som underveis (`track`). */
let batchTimer: ReturnType<typeof setTimeout> | undefined;
let batchDone: (() => void) | undefined;

/**
 * Be om opplesningen av `source` i neste samlede kall. Kallet sendes når det har vært rolig i
 * [`SPEECH_SETTLE_MS`] etter den første forespørselen, så alle formlene som vises samtidig (en hel
 * CAS-logg) går i ett kall, ikke ett hver. Returverdien trekker forespørselen tilbake.
 */
function requestSpeech(source: string, done: (said: string) => void) {
  let waiting = wanted.get(source);
  if (!waiting) wanted.set(source, (waiting = new Set()));
  waiting.add(done);
  if (batchTimer === undefined) {
    batchDone = track();
    batchTimer = setTimeout(() => void flush(), SPEECH_SETTLE_MS);
  }
  return () => {
    waiting.delete(done);
    if (waiting.size === 0 && wanted.get(source) === waiting) wanted.delete(source);
  };
}

async function flush() {
  batchTimer = undefined;
  const settled = batchDone;
  batchDone = undefined;
  const batch = wanted;
  wanted = new Map();
  const lang = language();
  const texts = [...batch.keys()];
  // Kallet under regnes selv som underveis (`call`).
  if (texts.length === 0) {
    settled?.();
    return;
  }
  const sent = a11yApi.speech(texts);
  settled?.();
  try {
    const said = await sent;
    texts.forEach((text, i) => {
      if (spoken.size >= MAX_SPOKEN) spoken.clear();
      spoken.set(`${lang} ${text}`, said[i]);
      batch.get(text)?.forEach((done) => done(said[i]));
    });
  } catch (reason) {
    // Formelen har fortsatt MathML.
    warned("Kunne ikke lage opplest matematikk:", reason);
  }
}

/** Uttrykket i `text` lest opp; `undefined` til svaret har kommet. Forespørslene samles. */
export function useSpeech(text: Accessor<string | undefined>): Accessor<string | undefined> {
  const [said, setSaid] = createSignal<string>();
  // Lesingen i beregningen, skrivingen og hentingen i anvendelsen (Solid 2).
  createEffect(
    () => ({ source: text(), lang: language(), moving: inMotion() }),
    ({ source, lang, moving }) => {
      if (!source) {
        setSaid(undefined);
        return;
      }
      const found = spoken.get(`${lang} ${source}`);
      if (found !== undefined) {
        setSaid(found);
        return;
      }
      // Det som er i bevegelse, leses opp når det står stille.
      if (moving) return;
      let current = true;
      const withdraw = requestSpeech(source, (value) => current && setSaid(value));
      return () => {
        current = false;
        withdraw();
      };
    },
  );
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

/** Strekmønster for hver av fargene i paletten, i fargenes rekkefølge. */
const DASHES: (number[] | null)[] = [null, [9, 5], [2, 4], [12, 4, 2, 4], [16, 6], [5, 3, 5, 9]];
/** Punktmerkene motoren kan tegne (`PointStyle`); punktene får dem etter tur. */
export const SHAPES = ["dot", "square", "diamond", "ring", "cross"] as const;
export type PatternShape = (typeof SHAPES)[number];

/** Merket et objekt har i grafikken når valget står på: streken og/eller punktmerket. */
export interface PatternMark {
  dash: number[] | null;
  shape: PatternShape;
  /** Motoren gir selv kurven en strek som ikke følger fargen; mønsteret erstatter den. */
  rotating: boolean;
  /** Objektet tegnes med strek (kurve, linje, mangekant …), ikke som punkt. */
  stroke: boolean;
}

/** Nummeret til fargen i paletten, fra 0. */
export function paletteIndex(color: string): number | undefined {
  const found = (OBJECT_PALETTE as readonly string[]).indexOf(color);
  return found < 0 ? undefined : found;
}

/** Slagene som tegnes med strek: de får strekmønsteret til fargen sin. */
const STROKED = new Set<ObjectKind>([
  "function",
  "equation",
  "curve",
  "conic",
  "line",
  "segment",
  "ray",
  "circle",
  "polygon",
  "vector",
  "inequality",
  "locus",
  "arc",
  "sector",
  "line3",
  "segment3",
  "circle3",
  "polygon3",
  "curve3",
]);
/** Kurvene der motoren selv gir hver ny kurve en strek (`next_curve_style`), uavhengig av fargen. */
const ROTATING = new Set<ObjectKind>(["function", "equation", "curve", "conic", "curve3"]);

/**
 * Merket hvert objekt har når valget står på. Kurver får strek etter fargen i paletten. Punkter
 * har ingen palettfarge (frie punkter er svarte, avhengige grå), så de får punktmerke etter tur
 * etter tur, i rekkefølgen objektene ble laget; et punkt beholder merket så lenge det finnes, så
 * de andre ikke bytter merke når et punkt skjules eller tas bort (U10). Merket er det mønsteret
 * gir; det som faktisk tegnes i 2D, kan være annerledes når eleven har valgt stil selv, og det
 * står i `drawn` (`patterned`).
 */
const shapes = new Map<number, PatternShape>();
onNewDocument(() => shapes.clear());

/** Merket punktet `id` har; et nytt punkt får det første merket som ikke er i bruk. */
function shapeOf(id: number): PatternShape {
  let shape = shapes.get(id);
  if (!shape) {
    const used = new Set(shapes.values());
    shape = SHAPES.find((s) => !used.has(s)) ?? SHAPES[shapes.size % SHAPES.length];
    shapes.set(id, shape);
  }
  return shape;
}

const marks = createRoot(() =>
  createMemo(() => {
    const found = new Map<number, PatternMark>();
    if (!patterns()) return found;
    const all = objects();
    const present = new Set(all.map((o) => o.id));
    for (const id of shapes.keys()) if (!present.has(id)) shapes.delete(id);
    for (const o of all) {
      if (o.kind === "point" || o.kind === "point3") {
        const shape = shapeOf(o.id);
        if (o.visible) found.set(o.id, { dash: null, shape, rotating: false, stroke: false });
      } else if (o.visible && STROKED.has(o.kind)) {
        const index = paletteIndex(o.color);
        if (index !== undefined) {
          found.set(o.id, {
            dash: DASHES[index],
            shape: "dot",
            rotating: ROTATING.has(o.kind),
            stroke: true,
          });
        }
      }
    }
    return found;
  }),
);

/** Det som ble tegnet i 2D sist, per objekt: den endelige stilen, med det eleven selv har valgt. */
const [drawn, setDrawn] = createRoot(() =>
  createSignal<ReadonlyMap<number, PatternMark>>(new Map()),
);
/** Det som sist ble satt i `drawn`; to visninger kan tegne i samme tick, før signalet er oppdatert. */
let drawnLast: ReadonlyMap<number, PatternMark> = new Map();
let drawnKey = "";

/**
 * Merket til objektet `id`, eller `undefined` når valget står av eller objektet ikke har noe. Er
 * objektet tegnet i 2D, er det den endelige stilen som gis, så raden og tegningen viser det samme.
 */
export function patternOf(id: number | null | undefined): PatternMark | undefined {
  if (id === null || id === undefined) return undefined;
  const planned = marks().get(id);
  return planned && (drawn().get(id) ?? planned);
}

/** Leser det `patterned` avhenger av, så en effekt kan spore det i beregningen og kalle `patterned`
 * (som skriver `drawn`) i anvendelsen. */
export function trackPatterns(): void {
  if (patterns()) marks();
}

/** Tegnelisten der objekter i ulike farger også har ulike mønstre, når brukeren har valgt det. */
export function patterned(list: DrawList): DrawList {
  if (!patterns()) return list;
  const final = new Map<number, PatternMark>();
  const result: DrawList = {
    items: list.items.map((item): DrawItem => {
      if (!("style" in item) || !("object" in item) || item.object === null) return item;
      const mark = marks().get(item.object);
      if (!mark) return item;
      if (item.type === "point") {
        final.set(item.object, mark);
        return mark.shape === "dot"
          ? item
          : ({ ...item, type: "marker", shape: mark.shape } as DrawItem);
      }
      // Et punkt med stil eleven har valgt (ring, kors …), tegnes slik og beholder den.
      if (item.type === "marker") {
        final.set(item.object, { ...mark, shape: item.shape });
        return item;
      }
      if (item.type === "polyline" || item.type === "circle" || item.type === "polygon") {
        // Motorens egen strek på kurver følger ikke fargen, så den byttes; en strek brukeren har
        // valgt på andre objekter står.
        const dash = mark.rotating ? mark.dash : (item.style.dash ?? mark.dash);
        final.set(item.object, { ...mark, dash });
        return { ...item, style: { ...item.style, dash } };
      }
      return item;
    }),
  };
  // Raden ved øyet viser det samme som er tegnet. Flere visninger tegner ulike objekter, så det
  // nye legges til det som står.
  const merged = new Map([...drawnLast, ...final]);
  const key = JSON.stringify([...merged]);
  if (key !== drawnKey) {
    drawnKey = key;
    drawnLast = merged;
    setDrawn(merged);
  }
  return result;
}
