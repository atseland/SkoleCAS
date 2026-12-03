// --- custom tools --- Verktøyene brukeren har laget, slik grensesnittet viser dem.
import { createEffect, createRoot, createSignal, on } from "solid-js";
import { customToolsApi, type CustomTool, type Shelves } from "./customToolsApi";
import { t, type Key } from "./i18n";
import { setTool, tool } from "./layout";
import { fail, refresh, revision } from "./state";

/** Verktøynavn i klikk og verktøyvalg: `custom:Navn`. */
export const PREFIX = "custom:";

/** Ikonene brukeren kan velge blant; navnet på ikonet er navnet på et innebygd verktøy. */
export const ICONS = [
  "point",
  "midpoint",
  "line",
  "segment",
  "ray",
  "vector",
  "perpendicular",
  "perpBisector",
  "angleBisector",
  "tangents",
  "circle",
  "circle3",
  "polygon",
  "regularPolygon",
  "angle",
  "median",
  "incircle",
  "arc",
  "sector",
  "compass",
  "ellipse",
  "parabola",
] as const;

const EMPTY: Shelves = { document: [], library: [], libraryHidden: false };

export const [shelves, setShelves] = createSignal<Shelves>(EMPTY);

export const loadTools = () => customToolsApi.list().then(setShelves).catch(fail);

// Innholdet kan ha byttet verktøy, f.eks. ved åpning eller nytt dokument.
createRoot(() => createEffect(on(revision, () => void loadTools(), { defer: true })));

/** Verktøyene som kan brukes: dokumentets går foran bibliotekets. */
export function usableTools(): CustomTool[] {
  const { document, library } = shelves();
  return [...document, ...library.filter((l) => document.every((d) => d.name !== l.name))];
}

const named = (id: string) =>
  id.startsWith(PREFIX) ? usableTools().find((x) => x.name === id.slice(PREFIX.length)) : undefined;

export const toolTitle = (id: string) =>
  id.startsWith(PREFIX) ? id.slice(PREFIX.length) : t(`tool.${id}` as Key);

export function toolHint(id: string): string {
  if (!id.startsWith(PREFIX)) return t(`hint.${id}` as Key);
  const found = named(id);
  if (!found) return "";
  const inputs = found.inputs.map((i) => `${i.name} (${t(`tools.kind.${kindKey(i.kind)}` as Key)})`);
  return t("tools.hint", { inputs: inputs.join(", ") });
}

/** Typene brukeren får navn på; resten kalles «objekt». */
const KINDS = [
  "point",
  "line",
  "segment",
  "ray",
  "circle",
  "polygon",
  "vector",
  "number",
  "angle",
  "function",
  "conic",
];
export const kindKey = (kind: string) => (KINDS.includes(kind) ? kind : "object");

/** Etter en endring: vis den nye samlingen, og gå bort fra et verktøy som er borte. */
export async function changeTools(action: Promise<Shelves>) {
  const next = await action;
  setShelves(next);
  if (tool().startsWith(PREFIX) && !named(tool())) setTool("move");
  await refresh();
}
