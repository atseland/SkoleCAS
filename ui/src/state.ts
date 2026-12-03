// Delt tilstand. Innholdet eies av Rust; her ligger en kopi og valgene for visningen.
import { batch, createSignal } from "solid-js";
import { reducedMotion } from "./a11y";
import { api, type CasRow, type DocumentState, type ObjectDto, type Slider } from "./api";
import { enterDocument, onNewDocument } from "./documentScope";
import { t } from "./i18n";
import { EngineCrashed, onEngineCrash, onHostFailure } from "./transport";

export const [objects, setObjects] = createSignal<ObjectDto[]>([]);
export const [casRows, setCasRows] = createSignal<CasRow[]>([]);
export const [documentState, setDocumentState] = createSignal<DocumentState>({
  name: null,
  dirty: false,
  canUndo: false,
  canRedo: false,
  // --- flyt ---
  generation: 0,
  revision: 0,
});
/** Øker hver gang innholdet kan ha endret seg. */
export const [revision, setRevision] = createSignal(0);
/** Melding om noe som gikk galt, vist øverst. */
export const [notice, setNotice] = createSignal<string>();

export const fail = (reason: unknown) =>
  setNotice(
    reason instanceof EngineCrashed
      ? String(reason)
      : t("engine.failed", { reason: String(reason) }),
  );

let refreshing: Promise<void> | undefined;
let stale = false;

/** Hent innholdet på nytt. Kall som kommer mens en henting pågår, slås sammen til én ny. */
export function refresh(): Promise<void> {
  stale = true;
  refreshing ??= (async () => {
    try {
      while (stale) {
        stale = false;
        const [nextObjects, nextRows, nextDocument] = await Promise.all([
          api.objects(),
          api.casRows(),
          api.documentState(),
        ]);
        batch(() => {
          // --- flyt --- Før innholdet vises, så ingenting fra forrige dokument treffer det.
          enterDocument(nextDocument.generation);
          setObjects(nextObjects);
          setCasRows(nextRows);
          setDocumentState(nextDocument);
          setRevision((r) => r + 1);
        });
      }
    } catch (reason) {
      fail(reason);
    } finally {
      refreshing = undefined;
    }
  })();
  return refreshing;
}

/** Utfør en endring i motoren og vis resultatet. */
export async function change<T>(action: Promise<T>): Promise<T | undefined> {
  try {
    const result = await action;
    await refresh();
    return result;
  } catch (reason) {
    fail(reason);
    return undefined;
  }
}

/** Sender bare den nyeste verdien når forrige kall er ferdig; til dra-bevegelser. */
export function latest<A extends unknown[]>(send: (...args: A) => Promise<unknown>) {
  let waiting: A | undefined;
  let draining: Promise<void> | undefined;
  async function drain() {
    while (waiting) {
      const next: A = waiting;
      waiting = undefined;
      await change(send(...next));
    }
    draining = undefined;
  }
  const sender = (...args: A) => {
    waiting = args;
    return (draining ??= drain());
  };
  /** Når alt som er bedt om, er sendt og vist. */
  sender.idle = () => draining ?? Promise.resolve();
  return sender;
}

// --- ytelse ---
/**
 * Bevegelsen `gesture` er sluppet: vent til siste verdi er sendt, og be motoren regne ut det den
 * har utsatt underveis.
 */
export async function release(sender: { idle: () => Promise<void> }, gesture: number) {
  await sender.idle();
  try {
    if (await api.endGesture(gesture)) await refresh();
  } catch (reason) {
    fail(reason);
  }
}
// --- /ytelse ---

let lastGesture = Date.now();
export const newGesture = () => ++lastGesture;

// Animasjonen lever utenfor radene, så den fortsetter når panelet skjules.
const running = new Map<number, number>();
const releasing = new Map<number, () => void>();
export const [playing, setPlaying] = createSignal<ReadonlySet<number>>(new Set<number>());
const publish = () => setPlaying(new Set(running.keys()));

/** Sekunder fra den ene enden av glideren til den andre. */
const SWEEP_SECONDS = 5;
// --- ytelse ---
/** Hvor ofte en animasjon henter tunge verdier som ellers ville ventet til den stoppes. */
const REFRESH_MS = 1000;
// --- /ytelse ---

export function pause(id: number) {
  const frame = running.get(id);
  if (frame === undefined) return;
  cancelAnimationFrame(frame);
  running.delete(id);
  releasing.get(id)?.();
  releasing.delete(id);
  publish();
}

export const pauseAll = () => [...running.keys()].forEach(pause);
// --- flyt ---
onNewDocument(pauseAll);

export function play(id: number) {
  const slider = (): Slider | undefined => objects().find((o) => o.id === id)?.slider ?? undefined;
  const start = slider();
  if (!start || running.has(id)) return;
  const gesture = newGesture();
  const send = latest((value: number) => api.setSlider(id, value, gesture));
  releasing.set(id, () => void release(send, gesture));
  let value = start.value;
  let direction = 1;
  let previous: number | undefined;
  let refreshed = performance.now();
  const tick = (now: number) => {
    // --- ytelse ---
    if (now - refreshed >= REFRESH_MS) {
      refreshed = now;
      void api.refreshPending().catch(fail);
    }
    // --- /ytelse ---
    const range = slider();
    if (!range) return pause(id);
    // --- a11y --- Med mindre bevegelse går glideren i rolige hopp, ett i sekundet.
    if (reducedMotion() && previous !== undefined && now - previous < 1000) {
      running.set(id, requestAnimationFrame(tick));
      return;
    }
    const longest = reducedMotion() ? 1 : 0.1;
    const elapsed = previous === undefined ? 0 : Math.min(longest, (now - previous) / 1000);
    previous = now;
    value += (direction * elapsed * (range.max - range.min)) / SWEEP_SECONDS;
    if (value >= range.max) [value, direction] = [range.max, -1];
    if (value <= range.min) [value, direction] = [range.min, 1];
    void send(value);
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

// --- flyt ---
onHostFailure(fail);

// --- skall ---
/** Korteste tid mellom to hentinger etter at motoren har stoppet en kommando. */
const RECOVER_MS = 2000;
let recovered = 0;

// Motoren har rullet tilbake det den holdt på med, så det som vises hentes på nytt. Feiler selve
// hentingen eller tegningen på samme måte, skal det ikke gå i ring.
onEngineCrash(() => {
  pauseAll();
  setNotice(t("engine.crashed"));
  if (Date.now() - recovered < RECOVER_MS) return;
  recovered = Date.now();
  void refresh();
});
// --- /skall ---
