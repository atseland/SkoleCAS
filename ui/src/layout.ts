// Delappene (forhåndsvalgte oppsett med verktøyliste) og panelene som vises.
import { createSignal } from "solid-js";
import { api, type SurfaceKind } from "./api";
import { APPS, type AppId, type ToolId } from "./generated/contract";
import type { Key } from "./i18n";
import { newest, serial } from "./queue";
import { change, documentState, fail, refresh, revision } from "./state";

export { APPS, type AppId };

export const PANELS = [
  "cas",
  "table",
  "sheet",
  "graphics",
  "graphics2",
  "graphics3d",
  "probability",
  "calculator",
  "protocol",
  "python",
] as const;
export type PanelId = (typeof PANELS)[number];

/**
 * Det som kan åpnes i stedet for innholdet i det første panelet, med tilbakepil i panelhodet:
 * Verditabell og Steg for steg i CAS-loggen (også i 3D).
 */
export type Drill = "table" | "protocol" | "regression";

export interface ToolGroup {
  title: Key;
  tools: ToolId[];
}

interface Preset {
  panels: PanelId[];
  tools: ToolGroup[];
}

const MOVE: ToolGroup = { title: "group.basic", tools: ["move"] };

export const PRESETS: Record<AppId, Preset> = {
  cas: {
    panels: ["cas", "graphics"],
    // Planverktøyene: kolonnen i grafikken (CORE i geometryTools.ts) og «Alle verktøy». Det de
    // lager, blir rader i loggen. «Substituer» står blant operasjonene i CAS-panelet.
    tools: [
      MOVE,
      { title: "group.points", tools: ["point", "pointOnObject", "midpoint", "intersect"] },
      { title: "group.lines", tools: ["line", "segment", "segmentFixed", "ray", "vector"] },
      {
        title: "group.constructions",
        tools: ["perpendicular", "parallel", "perpBisector", "angleBisector", "tangents"],
      },
      { title: "group.shapes", tools: ["polygon", "regularPolygon"] },
      { title: "group.circles", tools: ["circle", "circleRadius", "circle3", "compass"] },
      { title: "group.arcs", tools: ["semicircle", "arc", "arc3", "sector", "sector3"] },
      {
        title: "group.triangle",
        tools: ["median", "centroid", "circumcenter", "incenter", "incircle"],
      },
      { title: "group.locus", tools: ["locus"] },
      { title: "group.conics", tools: ["ellipse", "hyperbola", "parabola", "conic5"] },
      { title: "group.measure", tools: ["angle", "distance", "area", "slope"] },
      { title: "group.transform", tools: ["reflect", "rotate", "translate", "dilate"] },
      { title: "group.other", tools: ["slider", "text"] },
    ],
  },
  threeD: {
    // CAS-loggen eier objektene også her: romverktøyene gir rader. Verktøyene åpnes fra «Verktøy»
    // i korthodet (se AllTools).
    panels: ["cas", "graphics3d"],
    tools: [
      MOVE,
      { title: "group.points", tools: ["point", "intersect"] },
      { title: "layout.group.linesPlanes", tools: ["line", "plane"] },
      { title: "group.solids", tools: ["sphere", "prism", "pyramid"] },
      { title: "group.measure", tools: ["distance", "volume"] },
    ],
  },
  sheet: { panels: ["sheet", "graphics"], tools: [MOVE] },
  probability: { panels: ["probability"], tools: [] },
  calculator: { panels: ["calculator"], tools: [] },
  // Python-panelet er to felter (kode og resultat) og trenger bredden, så delappen viser det alene.
  python: { panels: ["python"], tools: [] },
};

/** Delappen appen starter i, og som «Nytt» og eksamen gir (dokumenter uten lagret oppsett). */
export const DEFAULT_APP: AppId = "cas";
export const [app, setAppSignal] = createSignal<AppId>(DEFAULT_APP);
export const [tool, setTool] = createSignal("move");
/** Delappene der grafikken kan skjules; i de andre er den alltid framme (eller finnes ikke). */
export const HIDEABLE_GRAPHICS: readonly AppId[] = ["cas", "sheet"];
const [hiddenGraphics, setHiddenGraphics] = createSignal<Partial<Record<AppId, boolean>>>({});
/** Verditabell, Steg for steg eller Regresjon, åpnet i CAS-loggen (se `Drill`). */
export const [drill, setDrill] = createSignal<Drill>();

/** Panelene som vises, fra venstre mot høyre. Oppsettet er fast for hver delapp. */
export const panels = (): PanelId[] =>
  PRESETS[app()].panels.filter((p) => p !== "graphics" || !hiddenGraphics()[app()]);

/** Standardbredden i piksler; paneler uten bredde deler resten av plassen. */
const WIDTHS: Partial<Record<AppId, Partial<Record<PanelId, number>>>> = {
  // Smalere enn i planet, så 3D-visningen beholder plassen den hadde ved siden av Utforsk.
  threeD: { cas: 440 },
  cas: { cas: 580 },
  sheet: { sheet: 680 },
};
/** Steg for steg trenger plass til tabellen, så panelet er bredere mens den er åpen. */
const PROTOCOL_WIDTH = 640;
/** Panelene som kan vise en `Drill` i stedet for innholdet sitt. */
const DRILL_HOSTS: readonly PanelId[] = ["cas"];
/** Panelet i denne delappen som viser Verditabell og Steg for steg, om den har et. */
const drillHost = (on: AppId = app()): PanelId | undefined =>
  PRESETS[on].panels.find((p) => DRILL_HOSTS.includes(p));
/** Grenser for dragbar bredde: panelet skal kunne leses, og grafikken må ikke forsvinne. */
export const PANEL_MIN = 280;
export const GRAPHICS_MIN = 320;
/** Elevens egen bredde per delapp (lagres med dokumentet); mangler den, gjelder standarden. */
const [custom, setCustom] = createSignal<Partial<Record<AppId, number>>>({});
/** Bredden i Steg for steg gjelder bare mens den er åpen og lagres ikke. */
const [protocolWidth, setProtocolWidth] = createSignal(PROTOCOL_WIDTH);

const inProtocol = () => drill() === "protocol" && drillHost() !== undefined;
/** Panelet med dragbar bredde: det første, når det har en standardbredde og grafikken står ved siden av. */
export const sizedPanel = (): PanelId | undefined => {
  const all = panels();
  const first = all.at(0);
  return all.length > 1 && first && WIDTHS[app()]?.[first] !== undefined ? first : undefined;
};
export const defaultWidth = (): number | undefined => {
  const p = sizedPanel();
  return p === undefined
    ? undefined
    : inProtocol() && p === drillHost()
      ? PROTOCOL_WIDTH
      : WIDTHS[app()]?.[p];
};
export const widthOf = (panel: PanelId): number | undefined => {
  if (inProtocol() && panel === drillHost()) return protocolWidth();
  const base = WIDTHS[app()]?.[panel];
  return base === undefined ? undefined : (custom()[app()] ?? base);
};
/** Panelet med dragbar bredde, med bredden det har nå og standardbredden. */
export const sizedSplit = () => {
  const panel = sizedPanel();
  if (panel === undefined) return undefined;
  const width = widthOf(panel);
  const fallback = defaultWidth();
  return width === undefined || fallback === undefined ? undefined : { panel, width, fallback };
};
export const clampWidth = (px: number, room = Infinity) =>
  Math.round(Math.max(PANEL_MIN, Math.min(px, Math.max(PANEL_MIN, room - GRAPHICS_MIN), 1200)));
/** Setter bredden på panelet `sizedPanel()`; `undefined` gir standarden tilbake. */
export function setPanelWidth(px: number | undefined) {
  if (inProtocol()) {
    setProtocolWidth(px ?? PROTOCOL_WIDTH);
    return;
  }
  const a = app();
  setCustom((all) => {
    const next = { ...all };
    const panel = sizedPanel();
    if (px === undefined || (panel && px === WIDTHS[a]?.[panel])) delete next[a];
    else next[a] = px;
    return next;
  });
}

export const graphicsHideable = () => HIDEABLE_GRAPHICS.includes(app());
export const graphicsShown = () => panels().some((p) => p.startsWith("graphics"));
export const toggleGraphics = () => setHiddenGraphics((all) => ({ ...all, [app()]: !all[app()] }));

/** Flaten motoren arbeider på for en delapp: 3D-fanen er rommet, alle andre er planet. */
export const surfaceOf = (on: AppId): SurfaceKind => (on === "threeD" ? "space" : "plane");

/**
 * Er innholdet som vises, fra flaten fanen hører til? Mellom et fanebytte og svaret fra motoren er
 * det ikke det, og da vises ikke arbeidsflaten: objektene og radene er den forrige flatens.
 */
export const surfaceReady = () => documentState().surface === surfaceOf(app());

/** Kallene som bytter flate går i rekkefølge, og bare det siste fanevalget får gjøre noe med feil. */
const surfaceCalls = serial();
const surfaceRequests = newest();

/**
 * Sørg for at flaten i motoren er den fanen `on` hører til, og vis innholdet derfra. Et verktøy
 * som er halvveis (`cancelTool`), avbrytes på flaten det startet på, før byttet; ellers ble det
 * stående der og avbrutt på den nye flaten i stedet.
 */
function syncSurface(on: AppId, cancelTool = false) {
  const current = surfaceRequests();
  const call = surfaceCalls(async () => {
    if (cancelTool) await api.toolCancel();
    return api.setSurface(surfaceOf(on));
  });
  if (collecting) return collecting(call, current);
  void change(call).then(() => confirmSurface(current));
}

/** Tar imot flatebyttene mens [`restoringSurface`] kjører, i stedet for at de henter selv. */
let collecting: ((call: Promise<unknown>, current: () => boolean) => void) | undefined;

/**
 * Kjør `restore` (oppsettet til et dokument som lastes), der flatebyttene ikke henter innholdet
 * selv: den som kaller, henter én gang når løftet er ferdig og byttene er utført, og kaller så
 * svaret, som retter opp et bytte som feilet (`confirmSurface`). Ellers ba både flatebyttet og den
 * som lastet, om hver sin henting av øyeblikksbildet.
 */
export async function restoringSurface(restore: () => void): Promise<() => Promise<void>> {
  const calls: Promise<unknown>[] = [];
  let last: (() => boolean) | undefined;
  collecting = (call, current) => {
    calls.push(call.catch(fail));
    last = current;
  };
  try {
    restore();
  } finally {
    collecting = undefined;
  }
  await Promise.all(calls);
  return async () => {
    if (last) await confirmSurface(last);
  };
}

/**
 * Står innholdet som vises, fortsatt på feil flate etter at byttet er forsøkt (byttet eller hentingen
 * feilet), hentes det på nytt, én gang til hvis hentingen feilet. Går det ikke, går fanen tilbake til
 * flaten som sist ble bekreftet, ellers blir arbeidsflaten stående tom. Siste fanevalg avgjør: et nytt
 * valg underveis overstyrer alt dette.
 */
async function confirmSurface(current: () => boolean) {
  for (let attempt = 0; attempt < 2; attempt++) {
    if (!current() || surfaceReady()) return;
    const before = revision();
    await refresh();
    // Hver vellykket henting øker `revision`; uten det feilet hentingen.
    if (revision() !== before) break;
  }
  if (!current() || surfaceReady()) return;
  setAppSignal(documentState().surface === "space" ? "threeD" : DEFAULT_APP);
}

export function setApp(next: AppId) {
  // Motorens valgte flate følger fanen. Kallet sendes før visningen bytter, så det som hentes for
  // den nye fanen, kommer fra riktig flate; kallene går i rekkefølge. Gjøres også når fanen ikke
  // endres, for et åpnet eller nytt dokument starter på planet i motoren.
  syncSurface(next, tool() !== "move");
  setAppSignal(next);
  setDrill(undefined);
  setProtocolWidth(PROTOCOL_WIDTH);
  setTool("move");
}

/** Gjør panelet synlig der det hører hjemme; bytter delapp om dette oppsettet ikke har det. */
export function showPanel(panel: PanelId) {
  if (panel === "graphics") {
    if (hiddenGraphics()[app()]) toggleGraphics();
    return;
  }
  // Verditabell og Steg for steg åpnes i CAS-loggen.
  if (panel === "table" || panel === "protocol") {
    if (!drillHost()) setApp(DEFAULT_APP);
    setDrill(panel);
    return;
  }
  if (panels().includes(panel)) return;
  const home = APPS.find((a) => PRESETS[a].panels.includes(panel));
  if (home) setApp(home);
}

/** Delappen og panelene slik de lagres med dokumentet. Størrelsen er 1, bortsett fra det dragbare panelet: der er den bredden i piksler. */
export const layoutState = () => ({
  app: app(),
  perspective: false,
  panels: panels().map((id) => ({
    id,
    size: (id === PRESETS[app()].panels[0] && custom()[app()]) || 1,
  })),
});

/** Eldre filer kan ha perspektiver og andre paneler; her brukes bare delappen og om grafikken vises. */
export function restoreLayout(state: {
  app: string;
  perspective: boolean;
  panels: { id: string; size: number }[];
}) {
  const next = APPS.find((a) => a === state.app);
  // Utforsk (`algebra`) i en eldre 3D-fil er CAS-loggen nå, og beholder bredden eleven ga den.
  const panelsOf = state.panels.map((p) => (p.id === "algebra" ? { ...p, id: "cas" } : p));
  const known = panelsOf.filter((p) => (PANELS as readonly string[]).includes(p.id));
  if (!next) return;
  // Dokumentets visningstilstand starter blank: ingen åpen Verditabell og ingen skjult grafikk fra før.
  setApp(next);
  setHiddenGraphics({});
  // Bredden gjelder bare det første panelet; størrelse 1 (eldre filer) betyr standardbredden.
  setCustom({});
  const wide = panelsOf.find((p) => p.id === PRESETS[next].panels[0])?.size;
  if (
    wide !== undefined &&
    WIDTHS[next]?.[PRESETS[next].panels[0]] !== undefined &&
    wide >= PANEL_MIN
  ) {
    setCustom({ [next]: clampWidth(wide) });
  }
  // En eldre fil med bare ukjente paneler (f.eks. «tools») gir delappen, og grafikken vises.
  const shown = known.length === 0 || known.some((p) => p.id === "graphics");
  if (HIDEABLE_GRAPHICS.includes(next) && !shown) setHiddenGraphics({ [next]: true });
}

/** Et dokument uten lagret oppsett (nytt, eksamen, første oppstart) starter i `DEFAULT_APP`. */
export function showDefaultApp() {
  // Flaten i motoren skal stemme med fanen også ved oppstart og etter «Ny», selv når fanen ikke byttes.
  if (app() !== DEFAULT_APP) setApp(DEFAULT_APP);
  else syncSurface(DEFAULT_APP);
  setDrill(undefined);
  setHiddenGraphics({});
  setCustom({});
}
