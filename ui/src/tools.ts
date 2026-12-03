// Tilstanden til det aktive verktøyet. Selve verktøyet ligger i Rust.
import { createSignal } from "solid-js";
import { api, type ToolClick, type ToolResult } from "./api";
import { errorText } from "./i18n";
import { fail, refresh, setNotice } from "./state";

/** Objektene verktøyet har valgt så langt. */
export const [picked, setPicked] = createSignal<number[]>([]);
/** Verktøyet venter på et tall. */
export const [needsValue, setNeedsValue] = createSignal(false);

export async function apply(result: ToolResult) {
  setPicked(result.selected);
  setNeedsValue(result.status === "needsValue");
  if (result.error) setNotice(errorText(result.error));
  if (result.status === "created") await refresh();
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
    setNeedsValue(false);
    return api.toolCancel();
  }).catch((reason) => {
    fail(reason);
    return false;
  });
}
