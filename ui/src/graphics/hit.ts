// Det grensesnittet selv finner under pekeren i tegnelisten: punkter, glidere og tekstfelt.
// Linjer, sirkler og flater finner motoren (`api.pick`).
import type { DrawItem, DrawList, Vec2 } from "../api";
import { SLIDER_PX, sliderGeometry, toScreen, type Camera, type Size } from "../render";

export type PointItem = Extract<DrawItem, { type: "point" | "marker" }>;
export type SliderItem = Extract<DrawItem, { type: "slider" }>;
type TextItem = Extract<DrawItem, { type: "textBox" }>;

/** Hvor nær pekeren må være et punkt, i piksler. */
const HIT_RADIUS = 14;

/** Tegnelisten slik den vises. */
export interface Shown {
  list: DrawList;
  camera: Camera;
  size: Size;
}

export const pointsOf = (list: DrawList) =>
  list.items.filter((i): i is PointItem => i.type === "point" || i.type === "marker");

/** Det nærmeste punktet innenfor rekkevidde. */
export function pointAt({ list, camera, size }: Shown, [x, y]: Vec2): PointItem | undefined {
  const distance = (p: PointItem) => {
    const [px, py] = toScreen(camera, size, p.pos);
    return Math.hypot(px - x, py - y);
  };
  return pointsOf(list)
    .filter((p) => distance(p) <= HIT_RADIUS)
    .sort((a, b) => distance(a) - distance(b))[0];
}

function overText({ camera, size }: Shown, item: TextItem, at: Vec2): boolean {
  const [x, y] = toScreen(camera, size, item.pos);
  const height = item.style.pointSize;
  const width = Math.max(24, item.plain.length * height * 0.55);
  return at[0] >= x && at[0] <= x + width && at[1] >= y - height && at[1] <= y + 5;
}

/** Det som kan gripes og ikke er et punkt: knotten på en glider, hele gliderfeltet eller en tekst. */
export type Widget =
  | { type: "knob" | "frame"; item: SliderItem }
  | { type: "text"; item: TextItem };

export function widgetAt(shown: Shown, at: Vec2): Widget | undefined {
  for (const item of shown.list.items) {
    if (item.type === "slider") {
      const { x, y, knob } = sliderGeometry(item, shown.camera, shown.size);
      const within = at[0] >= x - HIT_RADIUS && at[0] <= x + SLIDER_PX + HIT_RADIUS;
      const onTrack = within && Math.abs(at[1] - y) <= 9;
      if (onTrack || Math.hypot(at[0] - knob, at[1] - y) <= HIT_RADIUS)
        return { type: "knob", item };
      // Teksten over sporet er håndtaket som flytter hele feltet.
      if (within && !item.fixed && at[1] < y && at[1] > y - 30) return { type: "frame", item };
    } else if (item.type === "textBox" && item.draggable && overText(shown, item, at)) {
      return { type: "text", item };
    }
  }
  return undefined;
}

/** Objektet en høyreklikkmeny i `at` gjelder: et punkt, en tekst eller en glider. */
export function menuTarget(shown: Shown, at: Vec2): number | null | undefined {
  const text = shown.list.items.find(
    (i): i is TextItem => i.type === "textBox" && overText(shown, i, at),
  );
  const slider = shown.list.items.find((i): i is SliderItem => {
    if (i.type !== "slider") return false;
    const { x, y } = sliderGeometry(i, shown.camera, shown.size);
    return at[0] >= x - 8 && at[0] <= x + SLIDER_PX + 8 && Math.abs(at[1] - y) <= 24;
  });
  return pointAt(shown, at)?.object ?? text?.object ?? slider?.object;
}
