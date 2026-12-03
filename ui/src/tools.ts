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

let queue = Promise.resolve();

/** Klikkene sendes i rekkefølge, også når de kommer tett. */
export function click(send: ToolClick) {
  queue = queue.then(async () => {
    try {
      await apply(await api.toolClick(send));
    } catch (reason) {
      fail(reason);
    }
  });
}

export async function cancel(): Promise<boolean> {
  await queue;
  setPicked([]);
  setNeedsValue(false);
  try {
    return await api.toolCancel();
  } catch (reason) {
    fail(reason);
    return false;
  }
}
