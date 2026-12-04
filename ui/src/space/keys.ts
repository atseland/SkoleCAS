// Tastene på 3D-lerretet: kameraet, valg av punkt og flytting av det valgte.
import type { Vec2 } from "../api";
import { flowApi } from "../flow";
import { tool } from "../layout";
import type { Vec3 } from "../spaceApi";
import { change } from "../state";
import { pan, turn, zoom } from "./motion";
import type { PointItem, SpaceRenderer } from "./renderer";

export const ZOOM_STEP = 1.3;
export const TURN_STEP = Math.PI / 36;
/** Piksler visningen panoreres med per tastetrykk. */
const PAN_STEP = 40;

const ARROWS: Record<string, Vec2> = {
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
  function nudge(delta: Vec3): boolean {
    const point = options.points().find((p) => p.object === options.selected() && p.draggable);
    const view = options.renderer();
    if (!point || !view) return false;
    // Rust flytter fra der punktet er; scenen her kan henge etter.
    const units = view.unitsPerPx(point.pos);
    const step = 10 * units;
    void change(flowApi.nudgePoint(point.object!, delta.map((d) => d * step) as Vec3, units));
    return true;
  }

  const shift = (dx: number, dy: number) => pan(options.renderer(), dx, dy);

  return function keys(event: KeyboardEvent) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const arrow = ARROWS[event.key];
    const selected = options.selected();
    if (arrow && event.shiftKey) {
      if (!nudge([arrow[0], arrow[1], 0])) shift(arrow[0] * PAN_STEP, -arrow[1] * PAN_STEP);
    } else if (arrow) {
      turn(arrow[0] * TURN_STEP, arrow[1] * TURN_STEP);
    } else if (event.key === "PageUp" || event.key === "PageDown") {
      const up = event.key === "PageUp" ? 1 : -1;
      if (!nudge([0, 0, up])) shift(0, up * PAN_STEP);
    } else if (event.key === "+" || event.key === "=") zoom(ZOOM_STEP);
    else if (event.key === "-") zoom(1 / ZOOM_STEP);
    else if (event.key === "Home" || event.key === "0") options.home();
    else if (event.key.toLowerCase() === "n") {
      const ids = options.points().map((p) => p.object!);
      if (ids.length) options.select(ids[(ids.indexOf(selected!) + 1) % ids.length]);
    } else if (event.key === "Enter" && tool() !== "move" && selected !== null) {
      options.useTool(selected);
    } else if (event.key === "Enter") {
      options.enterList();
    } else if (event.key === "Escape" && tool() === "move" && selected !== null) {
      options.select(null);
    } else return;
    event.preventDefault();
  };
}
