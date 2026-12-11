// Pekerne på 2D-lerretet: panorer og klyp, klikk til verktøyene, og draing av punkter, objekter,
// glidere og tekster.
import { api, type DrawList, type Vec2 } from "../api";
import { beyondClick, localPoint, pinch } from "../canvasGestures";
import { tool } from "../layout";
import { prefsApi } from "../prefsApi";
import { sliderGeometry, toWorld, type Camera, type Size } from "../render";
import { clearMarks, openProperties, toggleMark } from "../selection";
import { dragSender, fail, newGesture, pauseAll, release } from "../state";
import { menuTarget, pointAt, widgetAt, type PointItem, type Shown, type SliderItem } from "./hit";

type Drag =
  | { type: "pan"; x: number; y: number }
  | { type: "point"; id: number; gesture: number; offset: Vec2 }
  | { type: "object"; id: number; gesture: number; start: Vec2 }
  /** Verktøyklikk som avgjøres når pekeren slippes. */
  | { type: "click"; x: number; y: number }
  /** Venter på å få vite hva som ligger under pekeren. */
  | { type: "pick"; x: number; y: number }
  /** Knotten på en glider i grafikkfeltet. */
  | { type: "value"; item: SliderItem; gesture: number }
  /** Hele gliderfeltet flyttes; `offset` er fra pekeren til venstre ende av sporet. */
  | { type: "widget"; id: number; gesture: number; offset: Vec2 };

export function graphicsPointers(options: {
  canvas: () => HTMLCanvasElement;
  camera: () => Camera;
  size: () => Size;
  list: () => DrawList;
  pan: (dx: number, dy: number) => void;
  zoom: (factor: number, at: Vec2) => void;
  select: (object: number | null) => void;
  hover: (point: PointItem | undefined) => void;
  /** Pekeren er flyttet til `world` på lerretet. */
  point: (world: Vec2) => void;
  /** Et klikk i `(x, y)` mens et verktøy er valgt. */
  useTool: (x: number, y: number, object: number | null) => void;
}) {
  const pointers = new Map<number, Vec2>();
  let drag: Drag | undefined;

  const move = dragSender((id: number, x: number, y: number, units: number, gesture: number) =>
    api.movePoint(id, x, y, units, gesture),
  );
  const moveObject = dragSender((id: number, dx: number, dy: number, gesture: number) =>
    api.dragObject(id, dx, dy, gesture),
  );
  const moveWidget = dragSender((id: number, x: number, y: number, gesture: number) =>
    prefsApi.moveSlider(id, x, y, gesture),
  );
  const slide = dragSender((id: number, offsetPx: number, gesture: number) =>
    api.dragSlider(id, offsetPx, gesture),
  );

  const position = (event: MouseEvent) => localPoint(options.canvas(), event);
  const shown = (): Shown => ({
    list: options.list(),
    camera: options.camera(),
    size: options.size(),
  });
  const world = (at: Vec2) => toWorld(options.camera(), options.size(), at);
  const units = () => 1 / options.camera().scale;

  /** Dra knotten til pekeren i `at`; motoren regner ut verdien. */
  function slideTo(item: SliderItem, at: Vec2, gesture: number) {
    const { x } = sliderGeometry(item, options.camera(), options.size());
    void slide(item.object, at[0] - x, gesture);
  }

  /** Grip en glider eller tekst under pekeren. */
  function grabWidget(at: Vec2, from: Vec2): boolean {
    const widget = widgetAt(shown(), at);
    if (!widget) return false;
    if (widget.type === "knob") {
      pauseAll();
      const gesture = newGesture();
      drag = { type: "value", item: widget.item, gesture };
      slideTo(widget.item, at, gesture);
    } else if (widget.type === "frame") {
      const { pos, object } = widget.item;
      drag = {
        type: "widget",
        id: object,
        gesture: newGesture(),
        offset: [pos[0] - from[0], pos[1] - from[1]],
      };
    } else {
      drag = { type: "object", id: widget.item.object, gesture: newGesture(), start: from };
      options.select(widget.item.object);
    }
    return true;
  }

  /**
   * Ctrl- eller Cmd-klikk merker objektet under pekeren for felles egenskaper, som på radene i
   * CAS-loggen. Ingenting dras.
   */
  async function mark(at: Vec2, from: Vec2) {
    let id = widgetAt(shown(), at)?.item.object ?? pointAt(shown(), at)?.object;
    if (id == null) {
      try {
        id = (await api.pick(from[0], from[1], units()))?.id;
      } catch (reason) {
        fail(reason);
      }
    }
    if (id == null) return;
    toggleMark(id);
    options.select(id);
  }

  function down(event: PointerEvent) {
    if (event.button !== 0) return;
    sent = undefined;
    options.canvas().setPointerCapture(event.pointerId);
    const at = position(event);
    pointers.set(event.pointerId, at);
    if (pointers.size > 1) {
      letGo();
      drag = undefined;
      return;
    }
    if (tool() !== "move") {
      drag = { type: "click", x: at[0], y: at[1] };
      return;
    }
    const from = world(at);
    if (event.ctrlKey || event.metaKey) {
      void mark(at, from);
      return;
    }
    if (grabWidget(at, from)) return;
    const hit = pointAt(shown(), at);
    if (hit?.draggable && hit.object !== null) {
      pauseAll();
      options.select(hit.object);
      drag = {
        type: "point",
        id: hit.object,
        gesture: newGesture(),
        offset: [hit.pos[0] - from[0], hit.pos[1] - from[1]],
      };
      return;
    }
    // Linjer, sirkler og mangekanter finnes av motoren.
    const pending: Drag = { type: "pick", x: at[0], y: at[1] };
    drag = pending;
    api
      .pick(from[0], from[1], units())
      .then((found) => {
        options.select(found?.id ?? null);
        // Et klikk på tomt lerret tar bort merkingen.
        if (!found) clearMarks();
        if (drag !== pending) return;
        if (found?.draggable && !found.point) {
          pauseAll();
          drag = { type: "object", id: found.id, gesture: newGesture(), start: from };
        } else drag = { type: "pan", x: at[0], y: at[1] };
      })
      .catch(fail);
  }

  /** Draing som sendes til motoren; den kan følge `pointerrawupdate` (se [`raw`]). */
  const engineDrag = () =>
    drag?.type === "point" ||
    drag?.type === "object" ||
    drag?.type === "value" ||
    drag?.type === "widget";
  /**
   * Stedet (i piksler og i planet) som sist ble sendt for draingen; samme sted sendes ikke to
   * ganger. Planet er med, så et nytt kamera under draingen (piltast) sender det nye stedet
   * (Codex 4b F2).
   */
  let sent: string | undefined;

  /** Dra det som holdes, til `at`. */
  function follow(at: Vec2, to: Vec2) {
    if (engineDrag()) {
      const place = `${at[0]},${at[1]},${to[0]},${to[1]}`;
      if (place === sent) return;
      sent = place;
    }
    if (drag?.type === "click") {
      if (beyondClick([drag.x, drag.y], at)) {
        options.pan(at[0] - drag.x, at[1] - drag.y);
        drag = { type: "pan", x: at[0], y: at[1] };
      }
    } else if (drag?.type === "pan") {
      options.pan(at[0] - drag.x, at[1] - drag.y);
      drag = { type: "pan", x: at[0], y: at[1] };
    } else if (drag?.type === "point") {
      void move(drag.id, to[0] + drag.offset[0], to[1] + drag.offset[1], units(), drag.gesture);
    } else if (drag?.type === "object") {
      void moveObject(drag.id, to[0] - drag.start[0], to[1] - drag.start[1], drag.gesture);
    } else if (drag?.type === "value") {
      slideTo(drag.item, at, drag.gesture);
    } else if (drag?.type === "widget") {
      void moveWidget(drag.id, to[0] + drag.offset[0], to[1] + drag.offset[1], drag.gesture);
    }
  }

  function moved(event: PointerEvent) {
    const at = position(event);
    const to = world(at);
    options.point(to);
    if (!pointers.has(event.pointerId)) {
      options.hover(pointAt(shown(), at));
      return;
    }
    if (pointers.size === 2) pinch(pointers, event.pointerId, at, options);
    else follow(at, to);
    pointers.set(event.pointerId, at);
  }

  /**
   * `pointerrawupdate` (Chromium, også WebView2): samme flytting som `pointermove`, men levert straks
   * i stedet for ved starten av neste bilde. Draing til motoren startes da opptil et bilde
   * tidligere (docs/ytelse.md, «Dra-steget i hovedtråden»). `pointermove` som følger, har samme sted
   * og sender ingenting nytt. Panorering, klyp og pekerstedet følger fortsatt `pointermove`.
   */
  function raw(event: Event) {
    const e = event as PointerEvent;
    if (!engineDrag() || pointers.size !== 1 || !pointers.has(e.pointerId)) return;
    const at = position(e);
    follow(at, world(at));
  }

  function up(event: PointerEvent) {
    if (drag?.type === "click" && pointers.has(event.pointerId)) {
      const start: Vec2 = [drag.x, drag.y];
      const [x, y] = world(start);
      options.useTool(x, y, pointAt(shown(), start)?.object ?? null);
    }
    end(event);
  }

  /** Pekeren er avbrutt eller mistet. */
  function end(event: PointerEvent) {
    pointers.delete(event.pointerId);
    letGo();
    drag = undefined;
    sent = undefined;
  }

  /** Bevegelsen som pågår, er sluppet. */
  function letGo() {
    if (drag?.type === "point") void release(move, drag.gesture);
    else if (drag?.type === "object") void release(moveObject, drag.gesture);
    else if (drag?.type === "value") void release(slide, drag.gesture);
    else if (drag?.type === "widget") void release(moveWidget, drag.gesture);
  }

  /** Høyreklikk på et objekt viser egenskapene. */
  async function contextMenu(event: MouseEvent) {
    event.preventDefault();
    const at = position(event);
    let id = menuTarget(shown(), at);
    if (id == null) {
      const [x, y] = world(at);
      try {
        id = (await api.pick(x, y, units()))?.id;
      } catch (reason) {
        fail(reason);
      }
    }
    if (id != null) openProperties(id);
  }

  return { down, move: moved, raw, up, end, contextMenu };
}
