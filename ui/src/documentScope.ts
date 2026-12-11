// Grensesnittets tilstand som hører til ett dokument: utkast, merking, åpne dialoger og valg. Den
// nullstilles samlet når et annet dokument tar over (nytt, åpne, gjenoppretting, eksamen), og
// arbeidsflaten bygges opp på nytt, så ingenting lokalt i komponentene blir med videre.
//
// Modul-tilstand melder seg med `onNewDocument`. Det som lever i en komponent, forsvinner med den.
import { createSignal, flush } from "solid-js";

const resets = new Set<() => void>();
const surfaceResets = new Set<() => void>();
const queues = new Set<() => unknown>();

function register<T>(set: Set<T>, item: T) {
  set.add(item);
  return () => void set.delete(item);
}

/** `reset` kalles når dokumentet byttes. Returverdien melder den av. */
export const onNewDocument = (reset: () => void) => register(resets, reset);

/**
 * `reset` kalles når flaten som vises, byttes mellom 2D og 3D (hver flate har sine egne objekter og
 * sin egen CAS-logg). For tilstand som viser til objekter eller rader i den ene flaten; resten av
 * dokumentet står. Returverdien melder den av.
 */
export const onSurfaceChange = (reset: () => void) => register(surfaceResets, reset);

/** `settled` er ferdig når endringene modulen holder i kø, er sendt og utført. */
export const onPendingEdits = (settled: () => unknown) => register(queues, settled);

/**
 * Send det som er halvskrevet, før dokumentet kanskje byttes ut: feltet med fokus forlates et
 * øyeblikk, som sender innholdet der feltet gjør det, og køene ventes ut.
 */
export async function flushEdits() {
  const field = document.activeElement;
  if (field instanceof HTMLInputElement && field.closest(".content")) {
    field.blur();
    field.focus({ preventScroll: true });
    // Feltets blur- og change-handlere kan ha skrevet til signaler (utkast, køer). I Solid 2 ser
    // en lesing det skrevne først når oppdateringen er kjørt; køene under leser med en gang.
    flush();
  }
  await settleEdits();
}

const [leaving, setLeaving] = createSignal(0);
/**
 * Et bytte av oppgave eller dokument pågår, fra det halvskrevne sendes til den nye vises. Tekst
 * skrevet da ville hørt til det som forlates, etter at det er sendt, og gått tapt; felt som ikke
 * stenges med arbeidsflaten (besvarelsen), tar ikke imot tekst så lenge.
 */
export const leavingDocument = () => leaving() > 0;

/** Kjør `work` (et bytte) med [`leavingDocument`] satt. */
export async function whileLeaving<T>(work: () => Promise<T>): Promise<T> {
  setLeaving((n) => n + 1);
  try {
    return await work();
  } finally {
    setLeaving((n) => n - 1);
  }
}

/** Vent til endringene modulene holder i kø, er sendt og utført. Rører ikke feltet med fokus. */
export const settleEdits = () => Promise.all([...queues].map((settled) => settled()));

const [epoch, setEpoch] = createSignal(1);
/** Øker hver gang dokumentet byttes. Et svar bestilt før det, gjelder ikke lenger. */
export { epoch as documentEpoch };

const [surfaces, setSurfaces] = createSignal(1);
/**
 * Øker hver gang flaten som vises (2D/3D) byttes, og arbeidsflaten bygges opp på nytt. Et svar som
 * kommer etter det, hører fortsatt til dokumentet og skal brukes på flaten kallet gjaldt; bare det
 * som styrer visningen (fokus, feilkort), hører til flaten som vises nå.
 */
export { surfaces as surfaceEpoch };

let current: number | undefined;

/** Motoren oppgir dokumentnummeret `generation`; er det et nytt, nullstilles tilstanden. */
export function enterDocument(generation: number) {
  const previous = current;
  current = generation;
  if (previous === undefined || previous === generation) return;
  resets.forEach((reset) => reset());
  setEpoch((n) => n + 1);
}

let currentSurface: string | undefined;

/** Motoren oppgir flaten som vises; er det en annen enn sist, nullstilles flatens tilstand. */
export function enterSurface(surface: string) {
  const previous = currentSurface;
  currentSurface = surface;
  if (previous === undefined || previous === surface) return;
  surfaceResets.forEach((reset) => reset());
  setSurfaces((n) => n + 1);
}
