// Delt tilstand. Innholdet eies av Rust; her ligger en kopi og valgene for visningen.
import { createEffect, createRoot, createSignal, untrack } from "solid-js";
import { reducedMotion } from "./a11y";
import {
  api,
  type CasRow,
  type DocumentState,
  type ObjectDto,
  type Slider,
  type SweepPhase,
} from "./api";
import { enterDocument, enterSurface, onNewDocument, onSurfaceChange } from "./documentScope";
import { t } from "./i18n";
import {
  call,
  EngineCrashed,
  logError,
  onEngineCrash,
  onHostFailure,
  onSurfaceSource,
  onTaskSource,
  reasonText,
  track,
} from "./transport";
import { warnUser } from "./toast";
import { coalescing } from "./queue";
import { inMotion, setAnimating, setDragging } from "./calm";
import type { Shelves } from "./customToolsApi";
import type { Snapshot, Subtasks, TaskList } from "./generated/dto";
import { applyObjects, applyRows, OutOfStep } from "./listChanges";

// Bare denne modulen skriver innholdet; resten leser.
const [objects, setObjects] = createSignal<ObjectDto[]>([]);
const [casRows, setCasRows] = createSignal<CasRow[]>([]);
const [documentState, setDocumentState] = createSignal<DocumentState>({
  name: null,
  dirty: false,
  canUndo: false,
  canRedo: false,
  generation: 0,
  documentGeneration: 0,
  revision: 0,
  surface: "plane",
});
// Et kall uten annen beskjed gjelder flaten som vises (se `transport.ts`).
onSurfaceSource(() => untrack(() => documentState().surface));
/** Øker hver gang innholdet kan ha endret seg. */
const [revision, setRevision] = createSignal(0);
/**
 * Som [`revision`], men til tegnelistene (`graphics/content.ts`). Når noe bare flyttes (draing,
 * animasjon), øker den før øyeblikksbildet er hentet, så tegnelisten bes om rett etter det og ikke
 * først når hele grensesnittet har tatt det imot (docs/ytelse.md, «Dra-steget i hovedtråden»).
 * Ellers øker den sammen med `revision`, etter at flaten og dokumentet i bildet er tatt i bruk.
 */
const [drawRevision, setDrawRevision] = createSignal(0);
export { drawRevision };
/** Oppgavene i dokumentet, til fanene. Kommer med øyeblikksbildet og svarene på `task_*`. */
const [taskList, setTaskListSignal] = createSignal<TaskList>({
  tasks: [],
  active: 0,
  restorable: null,
});
/**
 * Den valgte oppgaven, satt sammen med `taskList`. Kall som sendes rett etter et bytte, i samme
 * synkrone løp, skal ha den nye; i Solid 2 viser signalet den først når oppdateringene er kjørt.
 */
let activeTask = 0;
function setTaskList(next: TaskList) {
  activeTask = next.active;
  setTaskListSignal(next);
}
// Et kall gjelder oppgaven som er valgt da det sendes; motoren avviser det etter et bytte.
onTaskSource(() => activeTask);
/** Deloppgavene i den valgte oppgaven og neste ledige merke (P3). Kommer med øyeblikksbildet. */
const [subtasks, setSubtasks] = createSignal<Subtasks>({ groups: [], next: "a" });
export { objects, casRows, documentState, revision, taskList, setTaskList, subtasks };

/** Meld fra om noe som gikk galt, og loggfør det. */
export function fail(reason: unknown) {
  logError(reason);
  warnUser(() =>
    reason instanceof EngineCrashed
      ? reasonText(reason)
      : t("engine.failed", { reason: reasonText(reason) }),
  );
}

// Verktøyene brukeren har laget kommer med øyeblikksbildet.
const [shelves, setShelves] = createSignal<Shelves>({
  document: [],
  library: [],
  libraryHidden: false,
});
export { shelves };
/**
 * Merkene på listene som allerede vises. Motoren sender bare endringene i objektene og radene
 * siden merket, og deloppgavene og verktøyene bare når de er andre; tom tekst gir hele lista.
 */
const known = { objects: "", casRows: "", subtasks: "", tools: "" };
/**
 * Objektene og radene som vises, slik de ble satt. Endringene flettes inn i disse, ikke i
 * signalene: i Solid 2 kan et signal vise den gamle verdien rett etter at det er satt.
 */
let shownObjects: ObjectDto[] = [];
let shownRows: CasRow[] = [];

/** Vis en samling hentet utenom øyeblikksbildet; neste bilde sender den da på nytt. */
export function showShelves(next: Shelves) {
  known.tools = "";
  setShelves(next);
}

// Ved oppstart er ingenting hentet ennå.
const [drawingHeld, setDrawingHeld] = createSignal(true);
/**
 * Grafikken venter med nye tegnelister fra et dokument eller en oppgave lastes (`loadView`), til
 * innholdet er hentet: utsnittet og innstillingene som settes underveis, gjelder det nye innholdet,
 * og en tegneliste bedt om før det, ville blitt kastet med visningen. Likedan ved oppstart, til
 * første henting.
 */
export { drawingHeld };
/** Lastingen som holder grafikken nå; bare den slipper den (Codex F4). */
let holder = 0;
let loading = false;
/** Hold grafikken til [`releaseDrawing`] med samme merke. */
export function holdDrawing(): number {
  holder += 1;
  loading = true;
  setDrawingHeld(true);
  return holder;
}
/** Slipp grafikken, om ingen nyere lasting har holdt den siden. */
export function releaseDrawing(token: number) {
  if (token !== holder) return;
  loading = false;
  setDrawingHeld(false);
}

/** Samme innhold (verdier fra JSON: tall, tekst, lister og objekter). */
function equal(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const x = a as Record<string, unknown>;
  const y = b as Record<string, unknown>;
  const keys = Object.keys(x);
  if (keys.length !== Object.keys(y).length) return false;
  return keys.every((key) => key in y && equal(x[key], y[key]));
}

/**
 * `next`, men med det fra `previous` som har samme innhold: hele verdien, eller elementene på samme
 * plass i en liste, også i listene i et objekt (`TaskList.tasks`, Codex 4b F3). Signalet varsler da
 * ikke om det som er uendret, så under draing regnes bare de radene og objektene som er endret, ut
 * på nytt (docs/ytelse.md, «Dra-steget i hovedtråden»).
 */
function kept<T>(previous: T, next: T, depth = 0): T {
  if (equal(previous, next)) return previous;
  if (Array.isArray(previous) && Array.isArray(next)) {
    return next.map((item, i) => (equal(previous[i], item) ? previous[i] : item)) as T;
  }
  const plain = (v: unknown): v is Record<string, unknown> =>
    typeof v === "object" && v !== null && !Array.isArray(v);
  if (depth > 0 || !plain(previous) || !plain(next)) return next;
  const out: Record<string, unknown> = {};
  for (const key of Object.keys(next)) out[key] = kept(previous[key], next[key], depth + 1);
  return out as T;
}

/**
 * Flett objektene og radene i `next` inn i det som vises (`listChanges.ts`). Med endringer
 * beholder det uendrede referansen uten sammenligning; en hel liste sammenlignes med den som vises
 * (`kept`). Passer endringene ikke, hentes hele listene på nytt.
 */
function showLists(next: Snapshot) {
  let objectsNext: ObjectDto[];
  let rowsNext: CasRow[];
  try {
    objectsNext = applyObjects(shownObjects, next.objects);
    rowsNext = applyRows(shownRows, next.casRows);
  } catch (reason) {
    if (!(reason instanceof OutOfStep)) throw reason;
    logError(reason);
    known.objects = "";
    known.casRows = "";
    void refresh();
    return;
  }
  if (next.objects.kind === "all") objectsNext = kept(shownObjects, objectsNext);
  if (next.casRows.kind === "all") rowsNext = kept(shownRows, rowsNext);
  if (objectsNext !== shownObjects) setObjects((shownObjects = objectsNext));
  if (rowsNext !== shownRows) setCasRows((shownRows = rowsNext));
  known.objects = next.objectsStamp;
  known.casRows = next.casStamp;
}

/** Er det bedt om en henting som skyldes mer enn at noe flytter på seg? */
let more = false;
/** Se [`calmRevision`]. */
const [calm, setCalm] = createSignal(0);

const reload = coalescing(async () => {
  const onlyMoved = !more;
  more = false;
  const nextDraw = () => setDrawRevision(untrack(drawRevision) + 1);
  // Motoren svarer i rekkefølge, så tegnelisten som bes om nå, gjelder samme innhold som bildet, og
  // svaret på den kommer etter bildet. En flytting bytter verken flate eller dokument.
  if (onlyMoved) nextDraw();
  try {
    const next = await api.snapshot({ ...known });
    // Skrivingene samles til én oppdatering av Solid selv (Solid 2 har ikke `batch`).
    // Før innholdet vises, så ingenting fra forrige dokument treffer det.
    enterDocument(next.document.documentGeneration);
    // Likedan for flaten: det som viser til den forrige flatens objekter og rader, nullstilles.
    enterSurface(next.document.surface);
    showLists(next);
    if (next.tools) setShelves(next.tools);
    known.tools = next.toolsStamp;
    setDocumentState(next.document);
    setTaskList(kept(untrack(taskList), next.tasks));
    if (next.subtasks) setSubtasks(kept(untrack(subtasks), next.subtasks));
    known.subtasks = next.subtasksStamp;
    // Den nye verdien brukes direkte: i Solid 2 gir `revision()` her fortsatt den gamle.
    const nextRevision = untrack(revision) + 1;
    setRevision(nextRevision);
    if (!onlyMoved) nextDraw();
    if (!onlyMoved || !inMotion()) setCalm(nextRevision);
  } catch (reason) {
    // Svaret kan ha kommet fram til motoren uten å bli vist; neste henting tar hele listene.
    known.objects = "";
    known.casRows = "";
    known.subtasks = "";
    fail(reason);
  }
  // Ved oppstart slipper første henting grafikken, også når den feilet: ellers ble grafikken
  // stående. Under en lasting slipper lastingen den selv, så en henting fra en glider som
  // animeres, ikke slipper den før utsnittet er satt.
  if (!loading) setDrawingHeld(false);
});

/** Hent innholdet på nytt. Kall som kommer mens en henting pågår, slås sammen til én ny. */
export function refresh(): Promise<void> {
  more = true;
  return reload();
}

/**
 * Etter at dokumentet er byttet ut (nytt, åpne, gjenopprett, eksamen): hent hvilken oppgave som er
 * valgt, før noe annet sendes. Motoren avviser kall med en id fra forrige dokument
 * (`rpc::check_task`).
 */
export async function followTasks(): Promise<void> {
  try {
    setTaskList(await call<TaskList>("task_list", {}));
  } catch (reason) {
    fail(reason);
  }
}

/** Utfør en endring i motoren og vis resultatet. */
export async function change<T>(action: Promise<T>, show = refresh): Promise<T | undefined> {
  try {
    const result = await action;
    await show();
    return result;
  } catch (reason) {
    fail(reason);
    return undefined;
  }
}

/** Sender bare den nyeste verdien når forrige kall er ferdig og vist; til dra-bevegelser. */
export const latest = <A extends unknown[]>(send: (...args: A) => Promise<unknown>) =>
  coalescing((...args: A) => change(send(...args)));

let moves = 0;
let releases = 0;

/** Som [`latest`], men hentingen etterpå viser bare at noe har flyttet på seg. */
const moving = <A extends unknown[]>(send: (...args: A) => Promise<unknown>) =>
  coalescing((...args: A) => change(send(...args), () => reload()));

/** Som [`latest`], for verdier som dras: til [`release`] regnes noe for å være i bevegelse. */
export function dragSender<A extends unknown[]>(send: (...args: A) => Promise<unknown>) {
  const sender = moving(send);
  const dragged = (...args: A) => {
    moves++;
    setDragging(true);
    return sender(...args);
  };
  return Object.assign(dragged, { idle: sender.idle });
}

/**
 * Bevegelsen `gesture` er sluppet: vent til siste verdi er sendt, og be motoren regne ut det den
 * har utsatt underveis.
 */
export async function release(sender: { idle: () => Promise<void> }, gesture: number) {
  releases++;
  const before = moves;
  try {
    await sender.idle();
    if (await api.endGesture(gesture)) await refresh();
  } catch (reason) {
    fail(reason);
  } finally {
    releases--;
    // Er det dratt videre i mellomtiden, er det den nye bevegelsen som avslutter.
    if (before === moves) setDragging(false);
  }
}

// En glider melder ikke alltid fra når den slippes, f.eks. når den ender der den startet.
for (const type of ["pointerup", "pointercancel", "blur"]) {
  window.addEventListener(type, () => {
    // Den utsatte oppryddingen regnes som underveis.
    const done = track();
    setTimeout(() => {
      if (releases === 0) setDragging(false);
      done();
    });
  });
}

let lastGesture = Date.now();
export const newGesture = () => ++lastGesture;

// Animasjonen lever utenfor radene, så den fortsetter når panelet skjules.
const running = new Map<number, number>();
const releasing = new Map<number, () => Promise<void>>();
/** Slutten på animasjoner som er stoppet: det siste bildet sendes og gesten avsluttes. */
const settling = new Set<Promise<void>>();
const [playing, setPlaying] = createSignal<ReadonlySet<number>>(new Set<number>());
export { playing };
const publish = () => {
  setPlaying(new Set(running.keys()));
  setAnimating(running.size > 0);
};

/**
 * Som [`revision`], men står stille mens hentingene bare skyldes at noe dras eller animeres. Alt
 * annet som endres underveis, og slutten på bevegelsen, tar den igjen.
 */
export { calm as calmRevision };
createRoot(() =>
  createEffect(
    inMotion,
    (moves) => {
      if (!moves) setCalm(revision());
    },
    { defer: true },
  ),
);

/** Hvor ofte en animasjon henter tunge verdier som ellers ville ventet til den stoppes. */
const REFRESH_MS = 1000;

export function pause(id: number) {
  const frame = running.get(id);
  if (frame === undefined) return;
  cancelAnimationFrame(frame);
  running.delete(id);
  const settled = releasing.get(id)?.();
  releasing.delete(id);
  if (settled) {
    settling.add(settled);
    void settled.finally(() => settling.delete(settled));
  }
  publish();
}

export const pauseAll = () => [...running.keys()].forEach(pause);

/** Stopp alle animasjoner og vent til det siste de sendte, er utført. */
export async function stopAnimations() {
  pauseAll();
  await Promise.all([...settling]);
}
onNewDocument(pauseAll);
// Glideren som går, hører til flaten den står på; i den andre finnes den ikke.
onSurfaceChange(pauseAll);

export function play(id: number) {
  const slider = (): Slider | undefined => objects().find((o) => o.id === id)?.slider ?? undefined;
  if (!slider() || running.has(id)) return;
  const gesture = newGesture();
  // Motoren eier farten og vendingen; her telles bare bildene den ikke har fått ennå.
  let phase: SweepPhase | null = null;
  let frames: number[] = [];
  const send = moving(async () => {
    const waiting = frames;
    frames = [];
    phase = (await api.sweepSlider(id, phase, waiting, gesture)) ?? phase;
  });
  releasing.set(id, () => release(send, gesture));
  let previous: number | undefined;
  let refreshed = performance.now();
  const tick = (now: number) => {
    if (now - refreshed >= REFRESH_MS) {
      refreshed = now;
      void api.refreshPending().catch(fail);
    }
    if (!slider()) return pause(id);
    // Med mindre bevegelse går glideren i rolige hopp, ett i sekundet.
    if (reducedMotion() && previous !== undefined && now - previous < 1000) {
      running.set(id, requestAnimationFrame(tick));
      return;
    }
    // Et bilde som kommer sent, for eksempel etter at fanen har vært skjult, teller kort.
    const longest = reducedMotion() ? 1 : 0.1;
    frames.push(previous === undefined ? 0 : Math.min(longest, (now - previous) / 1000));
    previous = now;
    void send();
    running.set(id, requestAnimationFrame(tick));
  };
  running.set(id, requestAnimationFrame(tick));
  publish();
}

export function undo() {
  pauseAll();
  void change(api.undo());
}

export function redo() {
  pauseAll();
  void change(api.redo());
}

onHostFailure(fail);

/** Korteste tid mellom to hentinger etter at motoren har stoppet en kommando. */
const RECOVER_MS = 2000;
let recovered = 0;

// Motoren har rullet tilbake det den holdt på med, så det som vises hentes på nytt. Feiler selve
// hentingen eller tegningen på samme måte, skal det ikke gå i ring.
onEngineCrash(() => {
  pauseAll();
  warnUser(() => t("engine.crashed"));
  if (Date.now() - recovered < RECOVER_MS) return;
  recovered = Date.now();
  void refresh();
});
