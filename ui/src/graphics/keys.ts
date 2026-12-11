// Tastene på 2D-lerretet: panorering, flytting av det valgte punktet, valg og egenskaper.
import type { Vec2 } from "../api";
import { nudgePoint, sharedKey, type KeyedView } from "../canvasKeys";
import { tool } from "../layout";
import type { Camera } from "../render";
import { openProperties } from "../selection";
import type { PointItem } from "./hit";

export const ZOOM_STEP = 1.4;
/** Piksler visningen panoreres med per tastetrykk. */
const PAN_STEP = 40;

/** Retningene på skjermen, der loddrett vokser nedover. */
const ARROWS: Partial<Record<string, Vec2>> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

export function graphicsKeys(options: {
  camera: () => Camera;
  points: () => PointItem[];
  pan: (dx: number, dy: number) => void;
  zoom: KeyedView["zoom"];
  home: KeyedView["home"];
  selected: KeyedView["selected"];
  select: KeyedView["select"];
  useTool: KeyedView["useTool"];
  enterList: KeyedView["enterList"];
}) {
  const shared: KeyedView = {
    ...options,
    zoomStep: ZOOM_STEP,
    points: () => options.points().map((p) => p.object),
  };

  return function keys(event: KeyboardEvent) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    // Menytasten viser egenskapene til det valgte objektet, som høyreklikk.
    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
      const chosen = options.selected();
      if (chosen !== null) openProperties(chosen);
      event.preventDefault();
      return;
    }
    const arrow = ARROWS[event.key];
    if (arrow && event.shiftKey) {
      const point = options.points().find((p) => p.object === options.selected() && p.draggable);
      if (point && point.object != null)
        nudgePoint(point.object, [arrow[0], -arrow[1], 0], 1 / options.camera().scale);
    } else if (arrow) {
      options.pan(-arrow[0] * PAN_STEP, -arrow[1] * PAN_STEP);
    } else if (event.key === "Escape" && tool() === "move") {
      options.select(null);
    } else if (!sharedKey(event.key, shared)) return;
    event.preventDefault();
  };
}
