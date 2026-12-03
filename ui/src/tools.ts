// Tilstanden til det aktive verktøyet. Selve verktøyet ligger i Rust.
import { createSignal } from "solid-js";
import { a11yApi, announce, announceObjects } from "./a11y";
import { api, type ToolClick, type ToolResult, type Viewport } from "./api";
// --- custom tools ---
import { toolHint } from "./customTools";
import { onNewDocument } from "./documentScope";
import { errorText, t } from "./i18n";
import { tool } from "./layout";
import { fail, refresh } from "./state";
import { inform } from "./toast";

/** Objektene verktøyet har valgt så langt. */
export const [picked, setPicked] = createSignal<number[]>([]);
// --- layout-ux ---
/** Antall valg så langt, til framdriften i veiledningen. */
export const [pickCount, setPickCount] = createSignal(0);
/** Verktøyet venter på et tall. */
export const [needsValue, setNeedsValue] = createSignal(false);

// --- flyt --- Valgene er objekter i dokumentet.
onNewDocument(() => {
  setPicked([]);
  setPickCount(0);
  setNeedsValue(false);
});

export async function apply(result: ToolResult) {
  setPicked(result.selected);
  setPickCount(result.status === "created" ? 0 : result.picks);
  setNeedsValue(result.status === "needsValue");
  if (result.error) inform(errorText(result.error), "error");
  if (result.status === "created") await refresh();
  // --- a11y --- Utfallet leses opp; feil har sin egen varsling.
  void report(result);
}

async function report(result: ToolResult) {
  if (result.status === "created") await announceObjects(t("a11y.created"), result.created);
  else if (result.status === "ignored") announce(t("a11y.ignored"));
  else if (result.status === "pending") {
    const hint = toolHint(tool());
    if (result.selected.length === 0) announce(`${t("a11y.pending")} ${hint}`);
    else await announceObjects(`${t("a11y.pending")} ${hint} ${t("a11y.selected")}`, result.selected);
  }
}

/** Gi verktøyet et objekt valgt fra objektlisten, som om det ble klikket på. */
export function pickObject(id: number, viewport: Viewport) {
  const active = tool();
  void enqueue(async () => apply(await a11yApi.toolPick<ToolResult>(active, id, viewport))).catch(fail);
}

let queue: Promise<unknown> = Promise.resolve();

/** Verktøykommandoene sendes i rekkefølge, også når de kommer tett. */
function enqueue<T>(task: () => Promise<T>): Promise<T> {
  const next = queue.then(task);
  queue = next.catch(() => undefined);
  return next;
}

export function click(send: ToolClick) {
  void enqueue(async () => apply(await api.toolClick(send))).catch(fail);
}

export function cancel(): Promise<boolean> {
  return enqueue(() => {
    setPicked([]);
    setPickCount(0);
    setNeedsValue(false);
    return api.toolCancel();
  }).catch((reason) => {
    fail(reason);
    return false;
  });
}
