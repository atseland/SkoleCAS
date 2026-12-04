// Pekerne på 3D-lerretet: roter, panorer og klyp, klikk til verktøyene, og draing av punkter.
import type { Vec2 } from "../api";
import { beyondClick, localPoint, pinch } from "../canvasGestures";
import { pauseAll } from "../state";
import { tool } from "../layout";
import { pan, turn, zoom } from "./motion";
import { pointDragging, type PointDrag } from "./pointDrag";
import type { Hit, SpaceRenderer } from "./renderer";

/** Radianer per piksel når bakgrunnen dras. */
const TURN_PER_PX = 0.008;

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

  const position = (event: PointerEvent) => localPoint(options.canvas(), event);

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
      // I 3D zoomes det om sentrum av boksen, ikke om fingrene.
      pinch(pointers, event.pointerId, at, {
        pan: (x, y) => pan(options.renderer(), x, y),
        zoom: (factor) => zoom(factor),
      });
    } else if (drag?.type === "point") {
      point.follow(drag, at, event.shiftKey);
    } else if (drag) {
      if (drag.clicked && !beyondClick(drag.start, at)) return;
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
