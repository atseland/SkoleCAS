// Tastene 2D og 3D har felles på lerretet: zoom, hjem, neste punkt og Enter, og hakket et valgt
// punkt flyttes med. Piltastene og Escape gjør forskjellige ting og står hos hver visning.
import { flowApi } from "./flow";
import { tool } from "./layout";
import type { Vec3 } from "./spaceApi";
import { change } from "./state";

/** Piksler et punkt flyttes per tastetrykk. */
const NUDGE_PX = 10;

/** Flytt punktet `object` ett hakk i retningen `direction`. */
export function nudgePoint(object: number, direction: Vec3, unitsPerPx: number) {
  // Rust flytter fra der punktet er; tegningen her kan henge etter.
  const step = NUDGE_PX * unitsPerPx;
  void change(flowApi.nudgePoint(object, direction.map((d) => d * step) as Vec3, unitsPerPx));
}

export interface KeyedView {
  zoomStep: number;
  zoom: (factor: number) => void;
  home: () => void;
  /** Objektene til punktene som vises, i rekkefølgen N går gjennom dem. */
  points: () => (number | null)[];
  selected: () => number | null;
  select: (object: number | null) => void;
  /** Gi verktøyet det valgte objektet; `false` hvis visningen ikke kan nå. */
  useTool: (object: number) => boolean | void;
  /** Gå inn i listen over objektene. */
  enterList: () => void;
}

/** `false` hvis `key` ikke er en av de felles tastene. */
export function sharedKey(key: string, view: KeyedView): boolean {
  if (key === "+" || key === "=") view.zoom(view.zoomStep);
  else if (key === "-") view.zoom(1 / view.zoomStep);
  else if (key === "Home" || key === "0") view.home();
  else if (key.toLowerCase() === "n") {
    const ids = view.points();
    if (ids.length) view.select(ids[(ids.indexOf(view.selected()) + 1) % ids.length]);
  } else if (key === "Enter") {
    const chosen = view.selected();
    if (tool() === "move" || chosen === null || view.useTool(chosen) === false) view.enterList();
  } else return false;
  return true;
}
