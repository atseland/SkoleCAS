// Tilstanden til det aktive verktøyet. Selve verktøyet ligger i Rust.
import { createSignal } from "solid-js";
import { a11yApi, announce, announceObjects } from "./a11y";
import { api, type ToolClick, type ToolResult, type Viewport } from "./api";
import { toolHint } from "./customTools";
import { onNewDocument, onSurfaceChange } from "./documentScope";
import { errorText, t } from "./i18n";
import { app, tool } from "./layout";
import type { NextPick, ValueQuestion } from "./generated/dto";
import { fail, refresh } from "./state";
import { inform } from "./toast";
import { serial } from "./queue";

/** Objektene verktøyet har valgt så langt. */
export const [picked, setPicked] = createSignal<number[]>([]);
/** Antall valg så langt, til framdriften i veiledningen. */
export const [pickCount, setPickCount] = createSignal(0);
/** Navnene på de valgte objektene og hva neste valg bør være, til hjelpepillen. */
export const [pickedNames, setPickedNames] = createSignal<string[]>([]);
export const [pickNext, setPickNext] = createSignal<NextPick>();
/** Det verktøyet spør om, når det venter på et tall eller en tekst. */
export const [asked, setAsked] = createSignal<ValueQuestion>();
export const needsValue = () => asked() !== undefined;

// Valgene er objekter i dokumentet, på flaten verktøyet startet på (`setApp` avbryter det i motoren).
const forgetPicks = () => {
  setPicked([]);
  setPickCount(0);
  setPickedNames([]);
  setPickNext(undefined);
  setAsked(undefined);
};
onNewDocument(forgetPicks);
onSurfaceChange(forgetPicks);

export async function apply(result: ToolResult) {
  setPicked(result.selected);
  setPickCount(result.status === "created" ? 0 : result.picks);
  const waiting = result.status !== "created";
  setPickedNames(waiting ? result.selectedNames : []);
  setPickNext(waiting ? (result.next ?? undefined) : undefined);
  setAsked(result.asks ?? undefined);
  const { error } = result;
  if (error) inform(() => errorText(error), "error");
  if (result.status === "created") await refresh();
  // Utfallet leses opp; feil har sin egen varsling.
  void report(result);
}

async function report(result: ToolResult) {
  if (result.status === "created") await announceObjects(t("a11y.created"), result.created);
  else if (result.status === "ignored") announce(t("a11y.ignored"));
  else if (result.status === "pending") {
    const hint = toolHint(tool());
    if (result.selected.length === 0) announce(`${t("a11y.pending")} ${hint}`);
    else
      await announceObjects(`${t("a11y.pending")} ${hint} ${t("a11y.selected")}`, result.selected);
  }
}

/** Gi verktøyet et objekt valgt fra objektlisten, som om det ble klikket på. */
export function pickObject(id: number, viewport: Viewport) {
  const [active, from] = [tool(), app()];
  void enqueue(async () =>
    apply(await a11yApi.toolPick<ToolResult>(from, active, id, viewport)),
  ).catch(fail);
}

/** Verktøykommandoene sendes i rekkefølge, også når de kommer tett. */
const enqueue = serial();

export function click(send: ToolClick) {
  void enqueue(async () => apply(await api.toolClick(send))).catch(fail);
}

export function cancel(): Promise<boolean> {
  return enqueue(() => {
    setPicked([]);
    setPickCount(0);
    setPickedNames([]);
    setPickNext(undefined);
    setAsked(undefined);
    return api.toolCancel();
  }).catch((reason) => {
    fail(reason);
    return false;
  });
}
