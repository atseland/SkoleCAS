// Hvordan Utforsk ordner objektene: slik de ble lagt inn, eller i grupper etter type. Valget gjelder
// bare visningen; dokumentet og motoren beholder rekkefølgen objektene ble laget i.
import { createSignal } from "solid-js";
import type { ObjectDto, ObjectKind } from "./api";
import type { Key } from "./i18n";

export type Sorting = "order" | "type";

export const [sorting, setSorting] = createSignal<Sorting>("order");

export type Group =
  | "functions"
  | "sliders"
  | "points"
  | "lines"
  | "curves"
  | "shapes"
  | "numbers"
  | "lists"
  | "texts";

const KINDS: Record<ObjectKind, Group> = {
  function: "functions",
  number: "numbers",
  angle: "numbers",
  equation: "curves",
  inequality: "curves",
  circle: "curves",
  conic: "curves",
  curve: "curves",
  locus: "curves",
  arc: "curves",
  point: "points",
  point3: "points",
  line: "lines",
  segment: "lines",
  ray: "lines",
  vector: "lines",
  line3: "lines",
  segment3: "lines",
  vector3: "lines",
  curve3: "curves",
  polygon: "shapes",
  sector: "shapes",
  circle3: "shapes",
  polygon3: "shapes",
  plane: "shapes",
  sphere: "shapes",
  solid: "shapes",
  surface: "shapes",
  list: "lists",
  matrix: "lists",
  text: "texts",
};

/** Gruppene i den rekkefølgen de vises. */
export const GROUPS: Group[] = [
  "functions",
  "sliders",
  "points",
  "lines",
  "curves",
  "shapes",
  "numbers",
  "lists",
  "texts",
];

export const groupOf = (object: ObjectDto): Group => (object.slider ? "sliders" : KINDS[object.kind]);

export const groupLabel = (group: Group): Key => `group.${group}`;

/** Gruppene som er foldet sammen, bare i visningen. */
export const [folded, setFolded] = createSignal<ReadonlySet<Group>>(new Set());

export function toggleGroup(group: Group) {
  const next = new Set(folded());
  if (!next.delete(group)) next.add(group);
  setFolded(next);
}
