// Visningsvalgene for Python-delappen. De ligger i appinnstillingene (`AppSettings.python`, Rust
// renser og begrenser dem) og gjelder appen, ikke dokumentet.
import type { AppSettings, PythonSettings } from "../generated/dto";
import { PYTHON_FONT_SIZES, PYTHON_SPLIT_MAX, PYTHON_SPLIT_MIN } from "../generated/contract";
import { appSettings, setAppSettings } from "../prefs";
import { prefsApi } from "../prefsApi";
import { fail } from "../state";
import { coalescing } from "../queue";
import type { Verbosity } from "../python/announcer";

export const FONT_SIZES: readonly number[] = PYTHON_FONT_SIZES;
export type Layout = PythonSettings["layout"];

/** Kodefeltets andel av bredden ved side ved side, i prosent. */
export const SPLIT_MIN = PYTHON_SPLIT_MIN;
export const SPLIT_MAX = PYTHON_SPLIT_MAX;

/** Valgene før appens innstillinger er hentet; samme som Rust gir som standard. */
const DEFAULTS: PythonSettings = {
  completion: true,
  completionKeywords: true,
  liveCheck: true,
  wrap: false,
  layout: "auto",
  verbosity: "summary",
  fontSize: 15,
  fontSizeLarge: 24,
  split: 50,
};

/** Storskjerm er en global innstilling, ikke en Python-innstilling. */
const large = () => appSettings()?.largeScreen ?? false;

const current = (): PythonSettings => appSettings()?.python ?? DEFAULTS;

/** Bare den nyeste lagringen sendes når flere kommer tett (skriftstørrelse, skillelinje). */
const save = coalescing(async (next: AppSettings) => {
  try {
    await prefsApi.setAppSettings(next);
  } catch (reason) {
    fail(reason);
  }
});

function choose(change: Partial<PythonSettings>) {
  const all = appSettings();
  if (!all) return;
  const next = { ...all, python: { ...all.python, ...change } };
  setAppSettings(next);
  void save(next);
}

export const settings = {
  completion: () => current().completion,
  setCompletion: (completion: boolean) => choose({ completion }),
  keywords: () => current().completionKeywords,
  setKeywords: (completionKeywords: boolean) => choose({ completionKeywords }),
  liveCheck: () => current().liveCheck,
  setLiveCheck: (liveCheck: boolean) => choose({ liveCheck }),
  /** Storskjerm bryter alltid linjene. */
  wrap: () => current().wrap || large(),
  wrapChoice: () => current().wrap,
  setWrap: (wrap: boolean) => choose({ wrap }),
  large,
  setLarge: (largeScreen: boolean) => {
    const all = appSettings();
    if (!all) return;
    const next = { ...all, largeScreen };
    setAppSettings(next);
    void save(next);
  },
  layout: () => current().layout,
  setLayout: (layout: Layout) => choose({ layout }),
  verbosity: (): Verbosity => current().verbosity,
  setVerbosity: (verbosity: Verbosity) => choose({ verbosity }),
  // Storskjerm har sin egen skriftstørrelse, så bryteren alene gir lesbar tekst på tavla.
  fontSize: () => (large() ? current().fontSizeLarge : current().fontSize),
  setFontSize: (size: number) => choose(large() ? { fontSizeLarge: size } : { fontSize: size }),
  split: () => current().split,
  setSplit: (split: number) => choose({ split }),
};
