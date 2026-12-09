// Objektene som er merket for felles endring, og hvilke egenskapsdialogen viser.
import { createEffect, createRoot, createSignal, on } from "solid-js";
import { onNewDocument } from "./documentScope";
import { objects } from "./state";

export const [marked, setMarked] = createSignal<ReadonlySet<number>>(new Set<number>());

// Merkingen følger objektene: det som er slettet (også av angre), er ikke lenger merket.
createRoot(() =>
  createEffect(
    on(objects, (all) => {
      const alive = new Set(all.map((o) => o.id));
      const kept = [...marked()].filter((id) => alive.has(id));
      if (kept.length !== marked().size) setMarked(new Set(kept));
    }),
  ),
);

export function toggleMark(id: number) {
  const next = new Set(marked());
  if (!next.delete(id)) next.add(id);
  setMarked(next);
}

export const clearMarks = () => marked().size > 0 && setMarked(new Set<number>());

export const [propertiesFor, setPropertiesFor] = createSignal<number[]>();

/** Vis egenskapene til objektet (i en dialog), eller til alle de merkede når det er ett av dem. */
export function openProperties(id: number) {
  setPropertiesFor(marked().has(id) ? [...marked()] : [id]);
}

export const closeProperties = () => setPropertiesFor(undefined);

/** Objektet som skal få nytt navn. */
export const [renaming, setRenaming] = createSignal<number>();

onNewDocument(() => {
  clearMarks();
  setPropertiesFor(undefined);
  setRenaming(undefined);
});
