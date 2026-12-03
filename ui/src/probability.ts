// Sannsynlighetspanelet: typene fra crates/skolecas-api/src/probability.rs og hypothesis.rs, og
// panelets tilstand. Innstillingene eies av dokumentet i Rust; her ligger en kopi.
import { errorText } from "./i18n";
import { createSignal } from "solid-js";
import { onNewDocument, onPendingEdits } from "./documentScope";
import { fail, refresh } from "./state";
import { call } from "./transport";
import type { Distribution } from "./generated/contract";
export type { Distribution };
import { DISTRIBUTIONS } from "./generated/contract";
import type {
  Mode,
  BoundKey,
  TestKind,
  TestSettings,
  Settings,
  FieldError,
  Parameter,
  Bound,
  Bar,
  Sample,
  Chart,
  Outcome,
  Computed,
  TestOutcome,
  TestReply,
  Tick,
} from "./generated/dto";
export type {
  Mode,
  BoundKey,
  TestKind,
  TestSettings,
  Settings,
  FieldError,
  Parameter,
  Bound,
  Bar,
  Sample,
  Chart,
  Outcome,
  Computed,
  TestOutcome,
  TestReply,
  Tick,
};
import { MODES, TESTS } from "./generated/dto";
export { MODES, TESTS };
export { DISTRIBUTIONS };

export const fieldErrorText = (error: FieldError) =>
  error.code
    ? errorText({ code: error.code, name: error.name ?? null, message: error.message })
    : error.message;

export const probabilityApi = {
  settings: () => call<Settings>("probability_settings"),
  save: (settings: Settings) => call<boolean>("probability_save", { settings }),
  compute: (settings: Settings, target: string | null = null) =>
    call<Computed>("probability_compute", { settings, target }),
  nudge: (settings: Settings, bound: BoundKey, up: boolean) =>
    call<Settings | null>("probability_nudge", { settings, bound, up }),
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
