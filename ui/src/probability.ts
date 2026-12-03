// Sannsynlighetspanelet: typene fra crates/skolecas-api/src/probability.rs og hypothesis.rs, og
// panelets tilstand. Innstillingene eies av dokumentet i Rust; her ligger en kopi.
import { errorText } from "./i18n";
import { createSignal } from "solid-js";
import { onNewDocument, onPendingEdits } from "./documentScope";
import { fail, refresh } from "./state";
import { call } from "./transport";

export const DISTRIBUTIONS = [
  "binomial",
  "hypergeometric",
  "poisson",
  "normal",
  "uniform",
  "exponential",
  "studentT",
  "chiSquared",
] as const;
export type Distribution = (typeof DISTRIBUTIONS)[number];

export const MODES = ["left", "between", "right"] as const;
export type Mode = (typeof MODES)[number];

export const TESTS = [
  "zMean",
  "tMean",
  "proportion",
  "welch",
  "chiFit",
  "chiIndependence",
] as const;
export type TestKind = (typeof TESTS)[number];

export interface TestSettings {
  kind: TestKind;
  fields: Record<string, string>;
  alternative: "two" | "less" | "greater";
  alpha: string;
}

export interface Settings {
  distribution: Distribution;
  params: Partial<Record<Distribution, Record<string, string>>>;
  mode: Mode;
  a: string;
  b: string;
  cumulative: boolean;
  normalApproximation: boolean;
  test: TestSettings;
}

export interface FieldError {
  field: string;
  message: string;
  /** Koden grensesnittet oversetter, når feilen har en. */
  code?: string;
  name?: string;
}

export const fieldErrorText = (error: FieldError) =>
  error.code
    ? errorText({ code: error.code, name: error.name ?? null, message: error.message })
    : error.message;

export interface Parameter {
  key: string;
  symbol: string;
  text: string;
  value: number | null;
  min: number;
  max: number;
  step: number;
}

export interface Bound {
  value: number | null;
  text: string;
  step: number;
}

export interface Bar {
  x: number;
  p: number;
  c: number;
  pText: string;
  cText: string;
  selected: boolean;
}

/** `[x, tetthet, kumulativ]` */
export type Sample = [number, number, number];

export interface Chart {
  xMin: number;
  xMax: number;
  yMax: number;
  bars: Bar[];
  stride: number;
  curve: Sample[];
  shade: Sample[];
  approximation: Sample[];
  xTicks: Tick[];
  yTicks: Tick[];
  cumulativeTicks: Tick[];
  /** Teksten under pekeren for hvert punkt i `curve`. */
  readouts: string[];
}

/** En delestrek med merket slik det skal skrives. */
export interface Tick {
  value: number;
  label: string;
}

export interface Outcome {
  a: Bound;
  b: Bound;
  expression: string;
  probability: number;
  probabilityText: string;
  percentText: string;
  solved: boolean;
  inexact: boolean;
  approximation: {
    probability: number;
    text: string;
    mean: string;
    deviation: string;
    reasonable: boolean;
  } | null;
  chart: Chart;
}

export interface Computed {
  distribution: Distribution;
  discrete: boolean;
  params: Parameter[];
  moments: { mean: string; variance: string; deviation: string } | null;
  error: FieldError | null;
  result: Outcome | null;
}

export interface TestOutcome {
  symbol: string;
  statistic: number;
  statisticText: string;
  df: string | null;
  pValue: number;
  pValueText: string;
  alpha: number;
  alphaText: string;
  reject: boolean;
  hypotheses: { null: string; alternative: string } | null;
  sample: { symbol: string; text: string }[];
  interval: { parameter: string; level: string; low: number; high: number; text: string } | null;
  expected: string[][] | null;
  warnings: ("smallExpected" | "smallProportion" | "scaledExpected")[];
}

export interface TestReply {
  error: FieldError | null;
  result: TestOutcome | null;
}

export const probabilityApi = {
  settings: () => call<Settings>("probability_settings"),
  save: (settings: Settings) => call<boolean>("probability_save", { settings }),
  compute: (settings: Settings, target: string | null = null) =>
    call<Computed>("probability_compute", { settings, target }),
  test: (test: TestSettings) => call<TestReply>("probability_test", { test }),
};

// ---- Tilstand ---------------------------------------------------------------------------------

export const [settings, setSettings] = createSignal<Settings>();
/** Hvilken fane og visning som er åpen; lagres ikke i dokumentet. */
export const [section, setSection] = createSignal<"distributions" | "tests">("distributions");
export const [view, setView] = createSignal<"chart" | "table">("chart");

/** Nøklene i fast rekkefølge, så like innstillinger gir lik tekst. */
const canonical = (value: unknown): string =>
  JSON.stringify(value, (_, v) =>
    v && typeof v === "object" && !Array.isArray(v)
      ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => (a < b ? -1 : 1)))
      : v,
  );

/** Endringer som er vist, men ikke lagret ennå (en glider som dras). */
let previewing = false;
let saving = 0;
let queue: Promise<unknown> = Promise.resolve();

/** Hent innstillingene fra dokumentet, f.eks. etter angring eller åpning. */
export async function load() {
  if (saving > 0 || previewing) return;
  try {
    const stored = await probabilityApi.settings();
    if (saving > 0 || previewing) return;
    if (canonical(stored) !== canonical(settings())) setSettings(stored);
  } catch (reason) {
    fail(reason);
  }
}

/** Vis endringen uten å lagre den ennå. */
export function preview(next: Settings) {
  previewing = true;
  setSettings(next);
}

/** Vis og lagre endringen. Lagringene sendes i rekkefølge. */
export function commit(next: Settings) {
  previewing = false;
  setSettings(next);
  saving += 1;
  queue = queue
    .then(() => probabilityApi.save(next))
    .then(
      async (changed) => {
        saving -= 1;
        if (changed) await refresh();
      },
      (reason) => {
        saving -= 1;
        fail(reason);
      },
    );
}

/** Lagre det som vises, hvis en glider ble sluppet uten å melde fra om en endring. */
export function settle() {
  const shown = settings();
  if (previewing && shown) commit(shown);
}

export function setParameter(s: Settings, key: string, text: string): Settings {
  const own = { ...s.params[s.distribution], [key]: text };
  return { ...s, params: { ...s.params, [s.distribution]: own } };
}

// --- flyt ---
onPendingEdits(() => queue);
onNewDocument(() => {
  previewing = false;
  setSettings(undefined);
});
