// Delappene (forhåndsvalgte oppsett med verktøyliste) og panelene som vises.
import { createSignal } from "solid-js";
import { APPS, type AppId, type ToolId } from "./generated/contract";
import type { Key } from "./i18n";

export { APPS, type AppId };

export const PANELS = [
  "cas",
  "algebra",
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

/** Det som kan åpnes inne i Utforsk-panelet, med tilbakepil i panelhodet. */
export type Drill = "table" | "protocol" | "properties";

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
  graph: {
    panels: ["algebra", "graphics"],
    tools: [
      MOVE,
      { title: "group.points", tools: ["point", "pointOnObject", "intersect"] },
      { title: "group.other", tools: ["slider", "text"] },
    ],
  },
  geometry: {
    // Verktøyene står i kolonnen inne i grafikken (se ToolColumn).
    panels: ["algebra", "graphics"],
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
      { title: "group.triangle", tools: ["median", "centroid", "circumcenter", "incenter", "incircle"] },
      { title: "group.locus", tools: ["locus"] },
      { title: "group.conics", tools: ["ellipse", "hyperbola", "parabola", "conic5"] },
      { title: "group.measure", tools: ["angle", "distance", "area", "slope"] },
      { title: "group.transform", tools: ["reflect", "rotate", "translate", "dilate"] },
      { title: "group.other", tools: ["slider", "text"] },
    ],
  },
  threeD: {
    // Verktøyene åpnes fra «Verktøy» i korthodet (se AllTools).
    panels: ["algebra", "graphics3d"],
    tools: [
      MOVE,
      { title: "group.points", tools: ["point", "intersect"] },
      { title: "layout.group.linesPlanes", tools: ["line", "plane"] },
      { title: "group.solids", tools: ["sphere", "prism", "pyramid"] },
      { title: "group.measure", tools: ["distance", "volume"] },
    ],
  },
  cas: {
    panels: ["cas", "graphics"],
    // «Substituer» står blant operasjonene i CAS-panelet. Verktøyene står i kolonnen i grafikken
    // (CAS_CORE), og det de lager, blir rader.
    tools: [
      MOVE,
      { title: "group.points", tools: ["point"] },
      { title: "group.shapes", tools: ["circle", "polygon"] },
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
/** Verditabell, Steg for steg eller Egenskaper, åpnet inne i Utforsk. */
export const [drill, setDrill] = createSignal<Drill>();

/** Panelene som vises, fra venstre mot høyre. Oppsettet er fast for hver delapp. */
export const panels = (): PanelId[] =>
  PRESETS[app()].panels.filter((p) => p !== "graphics" || !hiddenGraphics()[app()]);

/** Standardbredden i piksler; paneler uten bredde deler resten av plassen. */
const WIDTHS: Partial<Record<AppId, Partial<Record<PanelId, number>>>> = {
  graph: { algebra: 440 },
  geometry: { algebra: 440 },
  threeD: { algebra: 440 },
  cas: { cas: 580 },
  sheet: { sheet: 680 },
};
/** Steg for steg trenger plass til tabellen, så Utforsk er bredere mens den er åpen. */
const PROTOCOL_WIDTH = 640;
/** Grenser for dragbar bredde: panelet skal kunne leses, og grafikken må ikke forsvinne. */
export const PANEL_MIN = 280;
export const GRAPHICS_MIN = 320;
/** Elevens egen bredde per delapp (lagres med dokumentet); mangler den, gjelder standarden. */
const [custom, setCustom] = createSignal<Partial<Record<AppId, number>>>({});
/** Bredden i Steg for steg gjelder bare mens den er åpen og lagres ikke. */
const [protocolWidth, setProtocolWidth] = createSignal(PROTOCOL_WIDTH);

const inProtocol = () => drill() === "protocol" && PRESETS[app()].panels[0] === "algebra";
/** Panelet med dragbar bredde: det første, når det har en standardbredde og grafikken står ved siden av. */
export const sizedPanel = (): PanelId | undefined => {
  const all = panels();
  const first = all[0];
  return all.length > 1 && first && WIDTHS[app()]?.[first] !== undefined ? first : undefined;
};
export const defaultWidth = (): number | undefined => {
  const p = sizedPanel();
  return p === undefined ? undefined : inProtocol() && p === "algebra" ? PROTOCOL_WIDTH : WIDTHS[app()]![p];
};
export const widthOf = (panel: PanelId): number | undefined => {
  if (panel === "algebra" && drill() === "protocol") return protocolWidth();
  const base = WIDTHS[app()]?.[panel];
  return base === undefined ? undefined : (custom()[app()] ?? base);
};
export const clampWidth = (px: number, room = Infinity) =>
  Math.round(Math.max(PANEL_MIN, Math.min(px, Math.max(PANEL_MIN, room - GRAPHICS_MIN), 1200)));
/** Setter bredden på panelet `sizedPanel()`; `undefined` gir standarden tilbake. */
export function setPanelWidth(px: number | undefined) {
  if (inProtocol()) return setProtocolWidth(px ?? PROTOCOL_WIDTH);
  const a = app();
  setCustom((all) => {
    const next = { ...all };
    if (px === undefined || px === WIDTHS[a]?.[sizedPanel() ?? "algebra"]) delete next[a];
    else next[a] = px;
    return next;
  });
}

export const graphicsHideable = () => HIDEABLE_GRAPHICS.includes(app());
export const graphicsShown = () => panels().some((p) => p.startsWith("graphics"));
export const toggleGraphics = () =>
  setHiddenGraphics((all) => ({ ...all, [app()]: !all[app()] }));

export function setApp(next: AppId) {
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
  if (panel === "table" || panel === "protocol") {
    if (!PRESETS[app()].panels.includes("algebra")) setApp("graph");
    setDrill(panel);
    return;
  }
  if (panel === "algebra" && drill()) setDrill(undefined);
  if (panels().includes(panel)) return;
  const home = APPS.find((a) => PRESETS[a].panels.includes(panel));
  if (home) setApp(home);
}

/** Delappen og panelene slik de lagres med dokumentet. Størrelsen er 1, bortsett fra det dragbare panelet: der er den bredden i piksler. */
export const layoutState = () => ({
  app: app(),
  perspective: false,
  panels: panels().map((id) => ({ id, size: (id === PRESETS[app()].panels[0] && custom()[app()]) || 1 })),
});

/** Eldre filer kan ha perspektiver og andre paneler; her brukes bare delappen og om grafikken vises. */
export function restoreLayout(state: { app: string; perspective: boolean; panels: { id: string; size: number }[] }) {
  const next = APPS.find((a) => a === state.app);
  const known = state.panels.filter((p) => (PANELS as readonly string[]).includes(p.id));
  if (!next) return;
  // Dokumentets visningstilstand starter blank: ingen åpen Egenskaper og ingen skjult grafikk fra før.
  setApp(next);
  setHiddenGraphics({});
  // Bredden gjelder bare det første panelet; størrelse 1 (eldre filer) betyr standardbredden.
  setCustom({});
  const wide = state.panels.find((p) => p.id === PRESETS[next].panels[0])?.size;
  if (wide !== undefined && WIDTHS[next]?.[PRESETS[next].panels[0]] !== undefined && wide >= PANEL_MIN) {
    setCustom({ [next]: clampWidth(wide) });
  }
  // En eldre fil med bare ukjente paneler (f.eks. «tools») gir delappen, og grafikken vises.
  const shown = known.length === 0 || known.some((p) => p.id === "graphics");
  if (HIDEABLE_GRAPHICS.includes(next) && !shown) setHiddenGraphics({ [next]: true });
}

/** Et dokument uten lagret oppsett (nytt, eksamen, første oppstart) starter i `DEFAULT_APP`. */
export function showDefaultApp() {
  if (app() !== DEFAULT_APP) setApp(DEFAULT_APP);
  setDrill(undefined);
  setHiddenGraphics({});
  setCustom({});
}
