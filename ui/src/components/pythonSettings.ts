// Valgene for Python-delappen. De ligger i appinnstillingene (`AppSettings.python`, Rust renser og
// begrenser dem) og gjelder appen, ikke dokumentet. Storskjerm og figurvisning er globale (Visning-menyen).
import type { AppSettings, PythonFigures, PythonSettings } from "../generated/dto";
import { PYTHON_SPLIT_MAX, PYTHON_SPLIT_MIN } from "../generated/contract";
import { appSettings, setAppSettings } from "../prefs";
import { prefsApi } from "../prefsApi";
import { fail } from "../state";
import { coalescing } from "../queue";
import type { Verbosity } from "../python/announcer";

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
  /** Figurene: «Som i Python» eller «Lettlest». Valget gjelder appen og står i Visning-menyen i toppfeltet. */
  figures: (): PythonFigures => appSettings()?.pythonFigures ?? "asPython",
  setFigures: (pythonFigures: PythonFigures) => {
    const all = appSettings();
    if (!all) return;
    const next = { ...all, pythonFigures };
    setAppSettings(next);
    void save(next);
  },
  layout: () => current().layout,
  setLayout: (layout: Layout) => choose({ layout }),
  verbosity: (): Verbosity => current().verbosity,
  setVerbosity: (verbosity: Verbosity) => choose({ verbosity }),
  split: () => current().split,
  setSplit: (split: number) => choose({ split }),
};
