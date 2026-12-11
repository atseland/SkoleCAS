// Tastene på 3D-lerretet: kameraet, valg av punkt og flytting av det valgte.
import type { Vec2 } from "../api";
import { nudgePoint, sharedKey, type KeyedView } from "../canvasKeys";
import { tool } from "../layout";
import type { Vec3 } from "../spaceApi";
import { pan, turn, zoom } from "./motion";
import type { PointItem, SpaceRenderer } from "./renderer";

export const ZOOM_STEP = 1.3;
export const TURN_STEP = Math.PI / 36;
/** Piksler visningen panoreres med per tastetrykk. */
const PAN_STEP = 40;

const ARROWS: Partial<Record<string, Vec2>> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, 1],
  ArrowDown: [0, -1],
};

export function spaceKeys(options: {
  renderer: () => SpaceRenderer | undefined;
  /** Punktene i scenen som hører til et objekt. */
  points: () => PointItem[];
  selected: () => number | null;
  select: (object: number | null) => void;
  useTool: (object: number | null) => void;
  home: () => void;
  /** Gå inn i listen over objektene. */
  enterList: () => void;
}) {
  /** Flytt det valgte punktet ett hakk; `false` hvis det ikke kan flyttes. */
  function nudge(direction: Vec3): boolean {
    const point = options.points().find((p) => p.object === options.selected() && p.draggable);
    const view = options.renderer();
    if (point?.object == null || !view) return false;
    nudgePoint(point.object, direction, view.unitsPerPx(point.pos));
    return true;
  }

  const shift = (dx: number, dy: number) => pan(options.renderer(), dx, dy);

  const shared: KeyedView = {
    zoomStep: ZOOM_STEP,
    zoom,
    home: options.home,
    points: () => options.points().map((p) => p.object),
    selected: options.selected,
    select: options.select,
    useTool: options.useTool,
    enterList: options.enterList,
  };

  return function keys(event: KeyboardEvent) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const arrow = ARROWS[event.key];
    if (arrow && event.shiftKey) {
      if (!nudge([arrow[0], arrow[1], 0])) shift(arrow[0] * PAN_STEP, -arrow[1] * PAN_STEP);
    } else if (arrow) {
      turn(arrow[0] * TURN_STEP, arrow[1] * TURN_STEP);
    } else if (event.key === "PageUp" || event.key === "PageDown") {
      const up = event.key === "PageUp" ? 1 : -1;
      if (!nudge([0, 0, up])) shift(0, up * PAN_STEP);
    } else if (event.key === "Escape" && tool() === "move" && options.selected() !== null) {
      options.select(null);
    } else if (!sharedKey(event.key, shared)) return;
    event.preventDefault();
  };
}
