// Delappene (forhåndsvalgte oppsett med verktøyliste) og panelene som vises.
import { createSignal } from "solid-js";
import { APPS, type AppId, type ToolId } from "./generated/contract";
import type { Key } from "./i18n";

export { APPS, type AppId };

export const PANELS = [
  "cas",
  "algebra",
  "tools",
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

/** Panelene i venstre sidefelt. Utenfor perspektivmodus vises ett av dem om gangen. */
export const SIDE_PANELS: PanelId[] = ["cas", "algebra", "tools", "table", "sheet", "protocol"];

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
    panels: ["tools", "graphics"],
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
    // Verktøyene har samme plass som i Geometri.
    panels: ["tools", "graphics3d"],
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
    // «Substituer» står blant operasjonene i CAS-panelet.
    tools: [MOVE],
  },
  sheet: { panels: ["sheet", "graphics"], tools: [MOVE] },
  probability: { panels: ["probability"], tools: [] },
  calculator: { panels: ["calculator"], tools: [] },
  // Python-panelet er to felter (kode og resultat) og trenger bredden, så delappen viser det alene.
  // Grafikk legges til ved siden av i perspektivmodus.
  python: { panels: ["python"], tools: [] },
};

const presets = () =>
  Object.fromEntries(APPS.map((a) => [a, [...PRESETS[a].panels]])) as Record<AppId, PanelId[]>;

/** Delappen appen starter i, og som «Nytt» og eksamen gir (dokumenter uten lagret oppsett). */
export const DEFAULT_APP: AppId = "cas";
export const [app, setAppSignal] = createSignal<AppId>(DEFAULT_APP);
export const [tool, setTool] = createSignal("move");
export const [perspective, setPerspective] = createSignal(false);
const [layouts, setLayouts] = createSignal(presets());
export const [weights, setWeights] = createSignal<Partial<Record<PanelId, number>>>({});

export const panels = () => layouts()[app()];

/** Regneark og forklaring trenger mer plass enn andre sidepaneler, og CAS er hovedsaken i CAS. */
const wide = (panel: PanelId) => panel === "sheet" || panel === "protocol" || (panel === "cas" && app() === "cas");

export const weight = (panel: PanelId) =>
  weights()[panel] ?? (wide(panel) ? 2 : SIDE_PANELS.includes(panel) ? 1 : 2.2);

export function setApp(next: AppId) {
  setAppSignal(next);
  setTool("move");
}

const setPanels = (next: PanelId[]) => setLayouts((all) => ({ ...all, [app()]: next }));

export function togglePanel(panel: PanelId) {
  const current = panels();
  if (current.includes(panel)) {
    setPanels(current.filter((p) => p !== panel));
  } else if (SIDE_PANELS.includes(panel)) {
    const rest = perspective() ? current : current.filter((p) => !SIDE_PANELS.includes(p));
    const at = rest.findIndex((p) => !SIDE_PANELS.includes(p));
    setPanels(at < 0 ? [...rest, panel] : [...rest.slice(0, at), panel, ...rest.slice(at)]);
  } else {
    setPanels([...current, panel]);
  }
}

export function resetLayout() {
  setPanels([...PRESETS[app()].panels]);
  setWeights({});
}

/** Delappen og panelene slik de lagres med dokumentet. */
export const layoutState = () => ({
  app: app(),
  perspective: perspective(),
  panels: panels().map((id) => ({ id, size: weight(id) })),
});

export function restoreLayout(state: {
  app: string;
  perspective: boolean;
  panels: { id: string; size: number }[];
}) {
  const next = APPS.find((a) => a === state.app);
  const known = state.panels.filter((p) => (PANELS as readonly string[]).includes(p.id));
  if (!next || known.length === 0) return;
  if (next !== app()) setApp(next);
  setPerspective(state.perspective);
  setPanels(known.map((p) => p.id as PanelId));
  setWeights((all) => ({ ...all, ...Object.fromEntries(known.map((p) => [p.id, p.size])) }));
}

/** Et dokument uten lagret oppsett (nytt, eksamen, første oppstart) starter i `DEFAULT_APP`. */
export function showDefaultApp() {
  if (app() !== DEFAULT_APP) setApp(DEFAULT_APP);
}
