// Verktøykolonnen (CAS) og «Alle verktøy»: hvilke verktøy som står hvor, og hva som huskes.
// Selve verktøyene ligger i Rust; her er bare oppstillingen og valget som huskes (se choices.ts).
import { createSignal } from "solid-js";
import {
  chosenVariants,
  pinnedTools,
  recentTools,
  setChosenVariants,
  setPinnedTools,
  setRecentTools,
} from "./choices";
import { PREFIX, usableTools } from "./customTools";
import type { ToolId } from "./generated/contract";
import { iconOr } from "./components/Icon";
import { onSurfaceChange } from "./documentScope";
import type { Key } from "./i18n";
import { app, PRESETS, setTool, type AppId, type ToolGroup } from "./layout";

/** Et kjerneverktøy i kolonnen. Det første i `tools` er standardvarianten. */
export interface CoreTool {
  label: Key;
  tools: ToolId[];
}

/** De seks kjerneverktøyene, med hurtigtast 1–6 i denne rekkefølgen. */
export const CORE: readonly CoreTool[] = [
  { label: "tool.move", tools: ["move"] },
  { label: "tool.point", tools: ["point"] },
  { label: "tool.segment", tools: ["segment", "segmentFixed"] },
  { label: "tool.polygon", tools: ["polygon", "regularPolygon"] },
  { label: "toolcolumn.circle", tools: ["circle", "circleRadius", "circle3"] },
  { label: "tool.angle", tools: ["angle"] },
];

/**
 * Delappene med verktøykolonnen. Det verktøyene lager i CAS, blir en rad i loggen (se `adopt` i
 * Rust).
 */
export const COLUMN_APPS: readonly AppId[] = ["cas"];
export const hasColumn = (on: AppId = app()) => COLUMN_APPS.includes(on);

/** Verktøygruppene en delapp har (`PRESETS` i layout.ts), til «Alle verktøy» og festet/sist brukt. */
export const groupsOf = (on: AppId = app()): readonly ToolGroup[] => PRESETS[on].tools;

const MAX_RECENT = 8;

/** «Alle verktøy» er åpent (kolonnen i CAS og knappen i 3D åpner det samme vinduet).
 * `ownedWrite`: vinduet setter den tilbake i sin egen opprydding (ellers en dev-feil i Solid 2). */
export const [allToolsOpen, setAllToolsOpen] = createSignal(false, { ownedWrite: true });
// Verktøylistene er ulike i 2D og 3D, så vinduet lukkes når flaten byttes.
onSurfaceChange(() => setAllToolsOpen(false));

/** Ikonet til et verktøy; et av brukerens egne har det ikonet brukeren valgte. */
export function iconFor(id: string): string {
  if (!id.startsWith(PREFIX)) return id;
  const own = usableTools().find((x) => x.name === id.slice(PREFIX.length));
  return iconOr(own?.icon ?? "", "tools");
}

/** Verktøyet kjerneknappen starter: varianten som sist ble valgt, ellers standardvarianten. */
export const variantOf = (core: CoreTool): ToolId =>
  core.tools.find((id) => chosenVariants().includes(id)) ?? core.tools[0];

/** Kjerneknappen verktøyet `id` er en variant av, om det er et kjerneverktøy. */
export const coreOf = (id: string): CoreTool | undefined =>
  CORE.find((c) => (c.tools as string[]).includes(id));

/** Alle verktøy en delapp har; de brukeren har laget kommer sist (bare der kolonnen står). */
export function toolsOf(on: AppId = app()): string[] {
  const own = groupsOf(on).flatMap((group) => group.tools) as string[];
  return hasColumn(on) ? [...own, ...usableTools().map((tool) => PREFIX + tool.name)] : own;
}

/** Verktøy som er en handling i et panel (som «Sett inn» i CAS), ikke en modus i grafikken. */
const toolActions = new Map<string, () => void>();

/**
 * Når verktøyet `id` velges, kjøres `run` i stedet, og «Flytt» blir valgt. Gir tilbake det som
 * fjerner handlingen; uten den blir `id` valgt som et vanlig verktøy.
 */
export function onToolAction(id: string, run: () => void): () => void {
  toolActions.set(id, run);
  return () => {
    if (toolActions.get(id) === run) toolActions.delete(id);
  };
}

/** Velg et verktøy fra kolonnen, hurtigtasten eller «Alle verktøy»; det huskes som sist brukt. */
export function selectTool(id: string) {
  const action = toolActions.get(id);
  setTool(action ? "move" : id);
  action?.();
  const core = coreOf(id);
  if (core && core.tools.length > 1) {
    const others = chosenVariants().filter((v) => !(core.tools as string[]).includes(v));
    setChosenVariants([...others, id]);
  }
  if (id !== "move")
    setRecentTools([id, ...recentTools().filter((r) => r !== id)].slice(0, MAX_RECENT));
}

/** Festede verktøy som finnes i delappen (et slettet eget verktøy er borte). */
export const pinned = (): string[] => pinnedTools().filter((id) => toolsOf().includes(id));
export const isPinned = (id: string) => pinnedTools().includes(id);
export const togglePin = (id: string) =>
  setPinnedTools(isPinned(id) ? pinnedTools().filter((p) => p !== id) : [...pinnedTools(), id]);

/** Sist brukte verktøy som finnes i delappen, det nyeste først. */
export const recent = (): string[] => recentTools().filter((id) => toolsOf().includes(id));
