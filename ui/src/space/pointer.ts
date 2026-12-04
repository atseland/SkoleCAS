// Pekerne på 3D-lerretet: roter, panorer og klyp, klikk til verktøyene, og draing av punkter.
import type { Vec2 } from "../api";
import { pauseAll } from "../state";
import { tool } from "../layout";
import { pan, turn, zoom } from "./motion";
import { pointDragging, type PointDrag } from "./pointDrag";
import type { Hit, SpaceRenderer } from "./renderer";

/** Radianer per piksel når bakgrunnen dras. */
const TURN_PER_PX = 0.008;
/** Beveger pekeren seg lenger enn dette, er det ikke lenger et klikk. */
const CLICK_SLOP = 5;

type Drag =
  /** Bakgrunnen dras: roter eller panorer. `clicked` er sant til pekeren har flyttet seg. */
  { type: "orbit" | "pan"; start: Vec2; clicked: boolean; hit?: Hit } | PointDrag;

export function spacePointers(options: {
  canvas: () => HTMLCanvasElement;
  renderer: () => SpaceRenderer | undefined;
  /** En peker er satt ned på lerretet. */
  pressed: () => void;
  hover: (hit: Hit | undefined) => void;
  select: (object: number | null) => void;
  /** Et klikk mens et verktøy er valgt. */
  useTool: (object: number | null, at: Vec2) => void;
}) {
  const pointers = new Map<number, Vec2>();
  let drag: Drag | undefined;
  const point = pointDragging(options.renderer);

  const position = (event: { clientX: number; clientY: number }): Vec2 => {
    const area = options.canvas().getBoundingClientRect();
    return [event.clientX - area.left, event.clientY - area.top];
  };

  function down(event: PointerEvent) {
    if (event.button > 2) return;
    options.canvas().setPointerCapture(event.pointerId);
    options.canvas().focus({ preventScroll: true });
    const at = position(event);
    pointers.set(event.pointerId, at);
    options.pressed();
    if (pointers.size > 1) {
      if (drag?.type === "point") point.end(drag);
      drag = undefined;
      return;
    }
    const hit = options.renderer()?.pick(...at);
    if (event.button === 0 && tool() === "move" && hit?.point?.draggable) {
      pauseAll();
      options.select(hit.object);
      drag = point.start(hit.object, hit.point.pos, at, event.shiftKey);
      return;
    }
    const panning = event.button !== 0 || event.shiftKey;
    drag = { type: panning ? "pan" : "orbit", start: at, clicked: event.button === 0, hit };
  }

  function move(event: PointerEvent) {
    const at = position(event);
    const previous = pointers.get(event.pointerId);
    if (!previous) {
      options.hover(options.renderer()?.pick(...at));
      return;
    }
    const [dx, dy] = [at[0] - previous[0], at[1] - previous[1]];
    if (pointers.size === 2) {
      const other = [...pointers].find(([id]) => id !== event.pointerId)![1];
      const before = Math.hypot(previous[0] - other[0], previous[1] - other[1]);
      const after = Math.hypot(at[0] - other[0], at[1] - other[1]);
      pan(options.renderer(), dx / 2, dy / 2);
      if (before > 0 && after > 0) zoom(after / before);
    } else if (drag?.type === "point") {
      point.follow(drag, at, event.shiftKey);
    } else if (drag) {
      if (drag.clicked && Math.hypot(at[0] - drag.start[0], at[1] - drag.start[1]) <= CLICK_SLOP) {
        return;
      }
      drag.clicked = false;
      if (drag.type === "pan") pan(options.renderer(), dx, dy);
      else turn(-dx * TURN_PER_PX, dy * TURN_PER_PX);
    }
    pointers.set(event.pointerId, at);
  }

  /** Pekeren er avbrutt eller mistet. */
  function end(event: PointerEvent) {
    pointers.delete(event.pointerId);
    if (drag?.type === "point") point.end(drag);
    drag = undefined;
  }

  function up(event: PointerEvent) {
    if (drag && drag.type !== "point" && drag.clicked && pointers.has(event.pointerId)) {
      if (tool() === "move") options.select(drag.hit?.object ?? null);
      else options.useTool(drag.hit?.object ?? null, drag.start);
    }
    end(event);
  }

  return { down, move, up, end };
}
