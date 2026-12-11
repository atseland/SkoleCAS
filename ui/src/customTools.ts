// Verktøyene brukeren har laget, slik grensesnittet viser dem.
import { customToolsApi, type CustomTool, type Shelves } from "./customToolsApi";
import { CUSTOM_TOOLS_ENABLED } from "./flags";
import { CUSTOM_TOOL_PREFIX, type ToolId } from "./generated/contract";
import { t, type Key } from "./i18n";
import { setTool, tool } from "./layout";
import { fail, refresh, shelves, showShelves } from "./state";

export { CUSTOM_TOOLS_ENABLED };

/** Verktøynavn i klikk og verktøyvalg: `custom:Navn`. */
export const PREFIX = CUSTOM_TOOL_PREFIX;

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
] as const satisfies readonly ToolId[];

// Samlingen følger innholdet gjennom øyeblikksbildet i state.ts.
export { shelves };

export const loadTools = () =>
  CUSTOM_TOOLS_ENABLED ? customToolsApi.list().then(showShelves).catch(fail) : Promise.resolve();

/** Verktøyene som kan brukes: dokumentets går foran bibliotekets. `from`: en samling som nettopp er vist. */
export function usableTools(from: Shelves = shelves()): CustomTool[] {
  if (!CUSTOM_TOOLS_ENABLED) return [];
  const { document, library } = from;
  return [...document, ...library.filter((l) => document.every((d) => d.name !== l.name))];
}

const named = (id: string, from?: Shelves) =>
  id.startsWith(PREFIX)
    ? usableTools(from).find((x) => x.name === id.slice(PREFIX.length))
    : undefined;

export const toolTitle = (id: string) =>
  id.startsWith(PREFIX) ? id.slice(PREFIX.length) : t(`tool.${id}` as Key);

export function toolHint(id: string): string {
  if (!id.startsWith(PREFIX)) return t(`hint.${id}` as Key);
  const found = named(id);
  if (!found) return "";
  const inputs = found.inputs.map(
    (i) => `${i.name} (${t(`tools.kind.${kindKey(i.kind)}` as Key)})`,
  );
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
  showShelves(next);
  // Mot `next`: i Solid 2 viser `shelves()` den nye samlingen først etter oppdateringen.
  if (tool().startsWith(PREFIX) && !named(tool(), next)) setTool("move");
  await refresh();
}
