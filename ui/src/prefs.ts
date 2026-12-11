// Innstillingene slik grensesnittet viser dem. Motoren eier dem; her holdes en kopi, og utsnitt og
// paneler sendes tilbake så de lagres med dokumentet.
import { createEffect, createRoot, createSignal, flush } from "solid-js";
import type { ViewId } from "./api";
import { onNewDocument } from "./documentScope";
import { language, setLanguage } from "./i18n";
import { layoutState, restoreLayout, restoringSurface, showDefaultApp } from "./layout";
import { prefsApi, type AppSettings, type DocSettings, type GraphicsSettings } from "./prefsApi";
import { orbit, restoreOrbit } from "./space/orbit";
import { fail, holdDrawing, refresh, releaseDrawing, revision } from "./state";
import { chooseTheme, theme } from "./theme";
import { setZoom, track } from "./transport";
import { cameras, HOME, pending, setPending, sizes, viewportOf } from "./viewstate";

const GRAPHICS: GraphicsSettings = {
  viewport: { xmin: -10, xmax: 10, ymin: -7, ymax: 7 },
  axesVisible: true,
  gridVisible: true,
  gridType: "major",
  numbersVisible: true,
  xLabel: "",
  yLabel: "",
  lockRatio: true,
  ratio: 1,
  background: "",
  viewportSaved: false,
};

/** Skriftstørrelsen grensesnittet er laget for. */
export const BASE_FONT = 14;

export const [docSettings, setDocSettings] = createSignal<DocSettings>({
  rounding: { mode: "significantFigures", digits: 10 },
  answerForm: "exact",
  angleUnit: "standard",
  labeling: "automatic",
  graphics: GRAPHICS,
  graphics2: GRAPHICS,
});
export const [appSettings, setAppSettings] = createSignal<AppSettings>();
export const [fontSize, setFontSizeSignal] = createSignal(BASE_FONT);

/** Piksler per enhet loddrett delt på vannrett. */
export function ratioOf(view: ViewId): number {
  const graphics = docSettings()[view];
  return graphics.lockRatio ? 1 : graphics.ratio;
}

/** Storskjerm gir ett trinn større tekst enn det som er valgt i Visning. */
const LARGE_SCREEN_STEP = 4;

export function setFontSize(size: number) {
  setFontSizeSignal(size);
}

/** Dokumentets nummer; `undefined` til dets utsnitt er hentet. */
let generation: number | undefined;
let timer: ReturnType<typeof setTimeout> | undefined;
/** En utsatt sending regnes som underveis. */
let queued: (() => void) | undefined;

function unschedule() {
  clearTimeout(timer);
  queued?.();
}

/** Slutt å sende utsnitt, f.eks. mens dokumentet byttes ut. */
export function holdView() {
  unschedule();
  generation = undefined;
}

/**
 * Vis dokumentet slik det ble lagret: innstillinger, paneler og utsnitt, og hent innholdet. Etter
 * et bytte av dokument eller oppgave hentes innholdet her, én gang, når flaten i motoren er valgt;
 * den som kaller, henter ikke selv.
 */
export async function loadView() {
  holdView();
  // Grafikken som står, viser det forrige innholdet; utsnittet og innstillingene settes under.
  const held = holdDrawing();
  let confirm = async () => {};
  try {
    const state = await prefsApi.viewState();
    setDocSettings(state.settings);
    const surfaced = restoringSurface(() =>
      state.layout ? restoreLayout(state.layout) : showDefaultApp(),
    );
    const next: ReturnType<typeof pending> = {};
    for (const view of ["graphics", "graphics2"] as const) {
      const bounds = state[view];
      if (bounds) next[view] = bounds;
      else cameras[view][1](HOME);
    }
    setPending(next);
    restoreOrbit(state.camera);
    generation = state.generation;
    schedule();
    confirm = await surfaced;
  } catch (reason) {
    fail(reason);
  }
  try {
    // Feiler hentingen, prøves den én gang til: ellers sto det forrige innholdet (en annen
    // oppgaves rader) redigerbart under den nye oppgaven (Codex F2). Hver vellykket henting øker
    // `revision`.
    const before = revision();
    await refresh();
    if (revision() === before) await refresh();
  } finally {
    releaseDrawing(held);
  }
  await confirm();
}

const bounds = (view: ViewId) => {
  const size = sizes[view][0]();
  if (!size || size.width < 1 || size.height < 1 || pending()[view]) return null;
  const { xmin, xmax, ymin, ymax } = viewportOf(
    { ...cameras[view][0](), ratio: ratioOf(view) },
    size,
  );
  return { xmin, xmax, ymin, ymax };
};

/** Send utsnitt og paneler straks, f.eks. før lagring. */
export async function flushView() {
  unschedule();
  const sent = generation;
  if (sent === undefined) return;
  try {
    const ack = await prefsApi.setViewState({
      generation: sent,
      layout: layoutState(),
      graphics: bounds("graphics"),
      graphics2: bounds("graphics2"),
      camera: orbit(),
    });
    // Motoren har byttet innhold uten at grensesnittet har hentet det ennå.
    if (!ack.accepted && generation === sent) await loadView();
    // Nullpunkter og andre søk uten definisjonsmengde følger utsnittet.
    else if (ack.refresh) await refresh();
  } catch (reason) {
    fail(reason);
  }
}

function schedule() {
  unschedule();
  queued = track();
  timer = setTimeout(() => void flushView(), 200);
}

createRoot(() => {
  createEffect(
    () => {
      // Alt som lagres, leses her, så en endring planlegger en ny sending.
      layoutState();
      bounds("graphics");
      bounds("graphics2");
      orbit();
    },
    () => schedule(),
  );
});

export async function applySettings(next: DocSettings) {
  setDocSettings(await prefsApi.setSettings(next));
  await refresh();
}

/** Valget som gjaldt før grader, så et bytte tilbake ikke endrer hvordan vinkler vises. */
let radianChoice: Exclude<DocSettings["angleUnit"], "degrees"> = "standard";
// Det hører til dokumentet.
onNewDocument(() => (radianChoice = "standard"));

/** Regner dokumentet i grader? Samme svar i alle delappene. */
export const inDegrees = () => docSettings().angleUnit === "degrees";

export async function setDegrees(on: boolean) {
  const now = docSettings().angleUnit;
  if ((now === "degrees") === on) return;
  if (now !== "degrees") radianChoice = now;
  await applySettings({ ...docSettings(), angleUnit: on ? "degrees" : radianChoice });
}

/** `current`: valgene det bygges på, når de nettopp er satt (Solid 2 viser dem først etter oppdateringen). */
export async function saveAppSettings(change: Partial<AppSettings>, current = appSettings()) {
  if (!current) return;
  const next = { ...current, ...change };
  setAppSettings(next);
  setAppSettings(await prefsApi.setAppSettings(next));
  // Et urørt dokument får nye standardvalg straks.
  setDocSettings((await prefsApi.viewState()).settings);
  await refresh();
}

/** Lesemodus og storskjerm står som attributter på roten (CSS leser dem); én effekt for alle veier inn. */
createRoot(() => {
  createEffect(
    () => ({
      dyslexia: appSettings()?.dyslexia ?? false,
      large: appSettings()?.largeScreen ?? false,
    }),
    ({ dyslexia, large }) => {
      const root = document.documentElement;
      root.toggleAttribute("data-dysleksi", dyslexia);
      root.toggleAttribute("data-storskjerm", large);
    },
  );
  createEffect(
    () => [fontSize(), appSettings()?.largeScreen ?? false] as const,
    ([size, large]) => {
      setZoom((size + (large ? LARGE_SCREEN_STEP : 0)) / BASE_FONT);
    },
    { defer: true },
  );
});

/** Hent appens valg ved oppstart, og husk senere bytter av språk og tema. */
export async function startPreferences() {
  try {
    const found = await prefsApi.appSettings();
    setAppSettings(found);
    if (found.language) setLanguage(found.language);
    // Motoren skriver menyen og filvelgerne, så den må kjenne et språk som bare er husket her.
    else if (language() !== "nb") await saveAppSettings({ language: language() }, found);
    if (found.theme) chooseTheme(found.theme);
    if (found.fontSize) setFontSize(found.fontSize);
  } catch (reason) {
    fail(reason);
  }
  // Valgene over er satt, men vises først etter oppdateringen i Solid 2. Uten `flush()` ville
  // effekten under starte med de gamle verdiene og lagre én gang for mye ved oppstart.
  flush();
  createRoot(() => {
    createEffect(
      () => [language(), theme()] as const,
      ([language, theme]) => void saveAppSettings({ language, theme }).catch(fail),
      { defer: true },
    );
  });
  await loadView();
}
