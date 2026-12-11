// Merkingen og redigeringen av den aktive cellen.
import { createEffect, createSignal, onSettled } from "solid-js";
import { onNewDocument } from "../documentScope";
import { cellName, edit, rangeName, selection, setSelection, sheetApi, type Pos } from "../sheet";
import { moved, type SheetDom, type SheetViewport } from "./sheetViewport";

/** `enter`: rett inntasting, `edit`: redigering i cellen, `bar`: i formellinjen. */
export type Mode = "enter" | "edit" | "bar";
export interface Editing {
  at: Pos;
  mode: Mode;
  text: string;
}

export type SheetEditing = ReturnType<typeof sheetEditing>;

export function sheetEditing(view: SheetViewport, dom: SheetDom) {
  // `ownedWrite`: en dialog som lukkes, gir fokus tilbake til formellinja i sin opprydding.
  const [editing, setEditing] = createSignal<Editing | undefined>(undefined, { ownedWrite: true });
  // Det halvskrevne hører til dokumentet; byttes det ut, skal det ikke skrives dit.
  onSettled(() => onNewDocument(() => setEditing(undefined)));

  function select(active: Pos, end: Pos = active) {
    setSelection({ active, end });
    view.reveal(end);
  }

  function step(dc: number, dr: number, extend: boolean) {
    const s = selection();
    if (extend) select(s.active, moved(s.end, dc, dr));
    else select(moved(s.active, dc, dr));
  }

  const focus = () => dom.sink.focus({ preventScroll: true });

  /** Rediger cellen `at`; den som nettopp har flyttet merkingen, sender cellen med. */
  function begin(mode: Mode, text?: string, at = selection().active) {
    view.reveal(at);
    const value = text ?? view.inputOf(at);
    setSelection({ active: at, end: at });
    setEditing({ at, mode, text: value });
  }

  const setText = (text: string) => setEditing((e) => e && { ...e, text });

  function commit() {
    const current = editing();
    if (!current) return;
    setEditing(undefined);
    const name = cellName(current.at);
    view.setKnown({ name, input: current.text });
    void edit(() => sheetApi.set(name, current.text));
  }

  function cancel() {
    setEditing(undefined);
  }

  function clearSelection() {
    const range = rangeName(selection());
    void edit(() => sheetApi.clear(range));
  }

  // Feltet er tomt når det ikke redigeres, så neste tegn starter fra blankt.
  createEffect(
    () => {
      const e = editing();
      return e && e.mode !== "bar" ? e.text : "";
    },
    (value) => {
      if (dom.sink.value !== value) dom.sink.value = value;
    },
  );

  return {
    editing,
    setEditing,
    select,
    step,
    focus,
    begin,
    setText,
    commit,
    cancel,
    clearSelection,
  };
}
