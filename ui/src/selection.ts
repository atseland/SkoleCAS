// Objektene som er merket for felles endring, og hvilke egenskapsdialogen viser.
import { createEffect, createRoot, createSignal } from "solid-js";
import { onNewDocument, onSurfaceChange } from "./documentScope";
import { objects } from "./state";

export const [marked, setMarked] = createSignal<ReadonlySet<number>>(new Set<number>());

// Merkingen følger objektene: det som er slettet (også av angre), er ikke lenger merket.
// Beregningen leser bare objektene (som `on(objects)` før); anvendelsen skriver.
createRoot(() =>
  createEffect(
    () => new Set(objects().map((o) => o.id)),
    (alive) => {
      const kept = [...marked()].filter((id) => alive.has(id));
      if (kept.length !== marked().size) setMarked(new Set(kept));
    },
  ),
);

/** Merk eller avmerk `id`; `true` når det er merket etterpå. */
export function toggleMark(id: number): boolean {
  let on = false;
  // Funksjonen får forrige setters verdi også i samme løp; `marked()` gir den gamle i Solid 2.
  setMarked((all) => {
    const next = new Set(all);
    on = !next.delete(id);
    if (on) next.add(id);
    return next;
  });
  return on;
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

const clearSelection = () => {
  clearMarks();
  setPropertiesFor(undefined);
  setRenaming(undefined);
};
onNewDocument(clearSelection);
// Utvalget følger ikke med til den andre flaten, som har sine egne objekter. Det tømmes i stedet for
// å huskes per flate: id-ene er ulike i 2D og 3D, så det som var merket, kan ikke merkes fra den
// andre flaten, og en gammel merking som dukker opp igjen ved retur, er ikke noe eleven ba om.
onSurfaceChange(clearSelection);
