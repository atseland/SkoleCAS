// Delt tilstand. Innholdet eies av Rust; her ligger en kopi og valgene for visningen.
import { createSignal } from "solid-js";
import { reducedMotion } from "./a11y";
import { api, type CasRow, type DocumentState, type ObjectDto, type Slider } from "./api";
import { t } from "./i18n";

export const [objects, setObjects] = createSignal<ObjectDto[]>([]);
export const [casRows, setCasRows] = createSignal<CasRow[]>([]);
export const [documentState, setDocumentState] = createSignal<DocumentState>({
  name: null,
  dirty: false,
  canUndo: false,
  canRedo: false,
});
/** Øker hver gang innholdet kan ha endret seg. */
export const [revision, setRevision] = createSignal(0);
/** Melding om noe som gikk galt, vist øverst. */
export const [notice, setNotice] = createSignal<string>();

export const fail = (reason: unknown) => setNotice(t("engine.failed", { reason: String(reason) }));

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
        setObjects(nextObjects);
        setCasRows(nextRows);
        setDocumentState(nextDocument);
        setRevision((r) => r + 1);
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
  let busy = false;
  return async (...args: A) => {
    waiting = args;
    if (busy) return;
    busy = true;
    while (waiting) {
      const next: A = waiting;
      waiting = undefined;
      await change(send(...next));
    }
    busy = false;
  };
}

let lastGesture = Date.now();
export const newGesture = () => ++lastGesture;

// Animasjonen lever utenfor radene, så den fortsetter når panelet skjules.
const running = new Map<number, number>();
export const [playing, setPlaying] = createSignal<ReadonlySet<number>>(new Set<number>());
const publish = () => setPlaying(new Set(running.keys()));

/** Sekunder fra den ene enden av glideren til den andre. */
const SWEEP_SECONDS = 5;

export function pause(id: number) {
  const frame = running.get(id);
  if (frame === undefined) return;
  cancelAnimationFrame(frame);
  running.delete(id);
  publish();
}

export const pauseAll = () => [...running.keys()].forEach(pause);

export function play(id: number) {
  const slider = (): Slider | undefined => objects().find((o) => o.id === id)?.slider ?? undefined;
  const start = slider();
  if (!start || running.has(id)) return;
  const gesture = newGesture();
  const send = latest((value: number) => api.setSlider(id, value, gesture));
  let value = start.value;
  let direction = 1;
  let previous: number | undefined;
  const tick = (now: number) => {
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
