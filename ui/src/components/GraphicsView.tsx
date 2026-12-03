import { createEffect, createMemo, createSignal, onCleanup, onMount, Show } from "solid-js";
import { api, type DrawItem, type DrawList, type Vec2, type ViewId } from "../api";
import { t, type Key } from "../i18n";
import { app, setTool, tool } from "../layout";
import { render, toScreen, toWorld, type Camera, type Size } from "../render";
import {
  change,
  documentState,
  latest,
  newGesture,
  objects,
  redo,
  revision,
  undo,
} from "../state";
import { colors } from "../theme";
import Icon from "./Icon";

const HOME: Camera = { cx: 0, cy: 0, scale: 60 };
const MIN_SCALE = 1e-9;
const MAX_SCALE = 1e9;
const ZOOM_STEP = 1.4;
/** Hvor nær pekeren må være et punkt, i piksler. */
const HIT_RADIUS = 14;

type PointItem = Extract<DrawItem, { type: "point" }>;
type Drag =
  | { type: "pan"; x: number; y: number }
  | { type: "point"; id: number; gesture: number; offset: Vec2 };

// Utsnittet huskes per visning når panelene bygges om.
const cameras: Record<ViewId, ReturnType<typeof createSignal<Camera>>> = {
  graphics: createSignal<Camera>(HOME),
  graphics2: createSignal<Camera>(HOME),
};

export default function GraphicsView(props: { view: ViewId }) {
  let canvas!: HTMLCanvasElement;
  const [camera, setCamera] = cameras[props.view] as [() => Camera, (v: Camera) => void];
  const [size, setSize] = createSignal<Size>({ width: 0, height: 0 });
  const [list, setList] = createSignal<DrawList>({ items: [] });
  const [failure, setFailure] = createSignal<string>();
  const [cursor, setCursor] = createSignal<Vec2>();
  const [hover, setHover] = createSignal<PointItem>();
  const [selected, setSelected] = createSignal<number | null>(null);
  const [announcement, setAnnouncement] = createSignal("");
  const pointers = new Map<number, Vec2>();
  let drag: Drag | undefined;
  let requested = 0;
  let shown = 0;

  const move = latest((id: number, x: number, y: number, units: number, gesture: number) =>
    api.movePoint(id, x, y, units, gesture),
  );

  // Ny tegneliste når utsnittet eller innholdet endres. Eldre svar enn det viste forkastes.
  createEffect(() => {
    const cam = camera();
    const s = size();
    revision();
    if (s.width < 1 || s.height < 1) return;
    const [xmin, ymax] = toWorld(cam, s, [0, 0]);
    const [xmax, ymin] = toWorld(cam, s, [s.width, s.height]);
    const sequence = ++requested;
    api
      .drawList(props.view, { xmin, xmax, ymin, ymax, widthPx: s.width, heightPx: s.height })
      .then((next) => {
        if (sequence < shown) return;
        shown = sequence;
        setList(next);
        setFailure(undefined);
      })
      .catch((reason) => setFailure(t("engine.failed", { reason: String(reason) })));
  });

  // Tegner straks med gjeldende kamera, også mens neste tegneliste er underveis.
  createEffect(() => {
    const s = size();
    const cam = camera();
    const current = list();
    const highlight = hover()?.object ?? selected();
    colors();
    const ratio = window.devicePixelRatio || 1;
    const width = Math.round(s.width * ratio);
    const height = Math.round(s.height * ratio);
    if (canvas.width !== width) canvas.width = width;
    if (canvas.height !== height) canvas.height = height;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    render(ctx, current, cam, s, ratio, highlight);
  });

  const description = createMemo(() => {
    const drawn = objects().filter(
      (o) => o.visible && !o.error && ["function", "equation", "point", "list"].includes(o.kind),
    );
    return drawn.length === 0
      ? t("graphics.nothing")
      : t("graphics.contains", { count: drawn.length, list: drawn.map((o) => o.text).join("; ") });
  });
  // Venter litt, så animasjon og dra ikke får skjermleseren til å lese uavbrutt.
  createEffect(() => {
    const text = description();
    const timer = setTimeout(() => setAnnouncement(text), 800);
    onCleanup(() => clearTimeout(timer));
  });

  const position = (event: { clientX: number; clientY: number }): Vec2 => {
    const box = canvas.getBoundingClientRect();
    return [event.clientX - box.left, event.clientY - box.top];
  };

  const points = () => list().items.filter((i): i is PointItem => i.type === "point");

  function pointAt([x, y]: Vec2): PointItem | undefined {
    const distance = (p: PointItem) => {
      const [px, py] = toScreen(camera(), size(), p.pos);
      return Math.hypot(px - x, py - y);
    };
    return points()
      .filter((p) => distance(p) <= HIT_RADIUS)
      .sort((a, b) => distance(a) - distance(b))[0];
  }

  /** Zoom slik at punktet `at` (skjermkoordinater) blir liggende. */
  function zoom(factor: number, at: Vec2 = [size().width / 2, size().height / 2]) {
    const cam = camera();
    const scale = Math.min(MAX_SCALE, Math.max(MIN_SCALE, cam.scale * factor));
    const [wx, wy] = toWorld(cam, size(), at);
    const keep = cam.scale / scale;
    setCamera({ scale, cx: wx + (cam.cx - wx) * keep, cy: wy + (cam.cy - wy) * keep });
  }

  function pan(dx: number, dy: number) {
    const cam = camera();
    setCamera({ ...cam, cx: cam.cx - dx / cam.scale, cy: cam.cy + dy / cam.scale });
  }

  function wheel(event: WheelEvent) {
    event.preventDefault();
    const lines = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : 1;
    // Klyp på styreflaten kommer som hjul med ctrl i noen nettlesere, med små utslag.
    const speed = event.ctrlKey ? 0.01 : 0.0015;
    zoom(Math.exp(-event.deltaY * lines * speed), position(event));
  }

  function pointerDown(event: PointerEvent) {
    if (event.button !== 0) return;
    canvas.setPointerCapture(event.pointerId);
    const at = position(event);
    pointers.set(event.pointerId, at);
    if (pointers.size > 1) {
      drag = undefined;
      return;
    }
    const hit = pointAt(at);
    if (tool() !== "move") {
      const [x, y] = toWorld(camera(), size(), at);
      void change(
        api.toolClick({
          app: app(),
          tool: tool(),
          view: props.view,
          x,
          y,
          unitsPerPx: 1 / camera().scale,
          object: hit?.object ?? null,
        }),
      );
      return;
    }
    setSelected(hit?.object ?? null);
    if (hit?.draggable && hit.object !== null) {
      const world = toWorld(camera(), size(), at);
      drag = {
        type: "point",
        id: hit.object,
        gesture: newGesture(),
        offset: [hit.pos[0] - world[0], hit.pos[1] - world[1]],
      };
    } else {
      drag = { type: "pan", x: at[0], y: at[1] };
    }
  }

  function pointerMove(event: PointerEvent) {
    const at = position(event);
    setCursor(toWorld(camera(), size(), at));
    const previous = pointers.get(event.pointerId);
    if (!previous) {
      setHover(pointAt(at));
      return;
    }
    if (pointers.size === 2) {
      const other = [...pointers].find(([id]) => id !== event.pointerId)![1];
      const before = Math.hypot(previous[0] - other[0], previous[1] - other[1]);
      const after = Math.hypot(at[0] - other[0], at[1] - other[1]);
      pan((at[0] - previous[0]) / 2, (at[1] - previous[1]) / 2);
      if (before > 0 && after > 0) zoom(after / before, [(at[0] + other[0]) / 2, (at[1] + other[1]) / 2]);
    } else if (drag?.type === "pan") {
      pan(at[0] - drag.x, at[1] - drag.y);
      drag = { type: "pan", x: at[0], y: at[1] };
    } else if (drag?.type === "point") {
      const [x, y] = toWorld(camera(), size(), at);
      void move(drag.id, x + drag.offset[0], y + drag.offset[1], 1 / camera().scale, drag.gesture);
    }
    pointers.set(event.pointerId, at);
  }

  function pointerEnd(event: PointerEvent) {
    pointers.delete(event.pointerId);
    drag = undefined;
  }

  function keys(event: KeyboardEvent) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const arrows: Record<string, Vec2> = {
      ArrowLeft: [-1, 0],
      ArrowRight: [1, 0],
      ArrowUp: [0, -1],
      ArrowDown: [0, 1],
    };
    const arrow = arrows[event.key];
    if (arrow && event.shiftKey) {
      const point = points().find((p) => p.object === selected() && p.draggable);
      if (point) {
        const units = 1 / camera().scale;
        const [x, y] = [point.pos[0] + arrow[0] * 10 * units, point.pos[1] - arrow[1] * 10 * units];
        void move(point.object!, x, y, units, newGesture());
      }
    } else if (arrow) {
      pan(-arrow[0] * 40, -arrow[1] * 40);
    } else if (event.key === "+" || event.key === "=") zoom(ZOOM_STEP);
    else if (event.key === "-") zoom(1 / ZOOM_STEP);
    else if (event.key === "Home" || event.key === "0") setCamera(HOME);
    else if (event.key.toLowerCase() === "n") {
      const ids = points().map((p) => p.object);
      if (ids.length) setSelected(ids[(ids.indexOf(selected()) + 1) % ids.length]);
    } else if (event.key === "Escape") {
      setSelected(null);
      setTool("move");
    } else return;
    event.preventDefault();
  }

  const coordinates = () => {
    const at = cursor();
    if (!at) return undefined;
    const decimals = Math.min(12, Math.max(0, Math.ceil(Math.log10(camera().scale))));
    return `(${at[0].toFixed(decimals)}, ${at[1].toFixed(decimals)})`;
  };

  const selectedText = () => objects().find((o) => o.id === selected())?.text;

  onMount(() => {
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      setSize({ width, height });
    });
    observer.observe(canvas.parentElement!);
    // WebKit melder klyp på styreflaten som egne hendelser.
    let pinch = 1;
    const gesture = (event: Event) => {
      event.preventDefault();
      const e = event as Event & { scale: number; clientX: number; clientY: number };
      if (event.type === "gesturechange") zoom(e.scale / pinch, position(e));
      pinch = event.type === "gesturestart" ? 1 : e.scale;
    };
    // Må være aktiv (ikke passiv) for at preventDefault skal virke.
    canvas.addEventListener("wheel", wheel, { passive: false });
    canvas.addEventListener("gesturestart", gesture);
    canvas.addEventListener("gesturechange", gesture);
    onCleanup(() => {
      observer.disconnect();
      canvas.removeEventListener("wheel", wheel);
      canvas.removeEventListener("gesturestart", gesture);
      canvas.removeEventListener("gesturechange", gesture);
    });
  });

  return (
    <div class="graphics">
      <canvas
        ref={canvas}
        tabindex="0"
        role="application"
        aria-label={t("graphics.canvas")}
        aria-describedby={`${props.view}-description`}
        style={{
          cursor: hover()?.draggable ? "move" : tool() === "move" ? "grab" : "crosshair",
        }}
        onPointerDown={pointerDown}
        onPointerMove={pointerMove}
        onPointerUp={pointerEnd}
        onPointerCancel={pointerEnd}
        onLostPointerCapture={pointerEnd}
        onPointerLeave={() => {
          setCursor(undefined);
          setHover(undefined);
        }}
        onKeyDown={keys}
      />
      <p id={`${props.view}-description`} class="visually-hidden" aria-live="polite">
        {announcement()}
        <Show when={selectedText()}>{(text) => ` ${t("graphics.selected", { text: text() })}`}</Show>
      </p>
      <div class="corner top-left">
        <button
          type="button"
          class="icon-button"
          aria-label={t("graphics.undo")}
          title={t("graphics.undo")}
          disabled={!documentState().canUndo}
          onClick={undo}
        >
          <Icon name="undo" />
        </button>
        <button
          type="button"
          class="icon-button"
          aria-label={t("graphics.redo")}
          title={t("graphics.redo")}
          disabled={!documentState().canRedo}
          onClick={redo}
        >
          <Icon name="redo" />
        </button>
      </div>
      <div class="corner bottom-right">
        <button
          type="button"
          class="icon-button"
          aria-label={t("graphics.home")}
          title={t("graphics.home")}
          onClick={() => setCamera(HOME)}
        >
          <Icon name="home" />
        </button>
        <button
          type="button"
          class="icon-button"
          aria-label={t("graphics.zoomIn")}
          title={t("graphics.zoomIn")}
          onClick={() => zoom(ZOOM_STEP)}
        >
          <Icon name="plus" />
        </button>
        <button
          type="button"
          class="icon-button"
          aria-label={t("graphics.zoomOut")}
          title={t("graphics.zoomOut")}
          onClick={() => zoom(1 / ZOOM_STEP)}
        >
          <Icon name="minus" />
        </button>
      </div>
      <Show when={tool() !== "move"}>
        <p class="active-tool" role="status">
          {t("graphics.activeTool", { tool: t(`tool.${tool()}` as Key) })}
        </p>
      </Show>
      <Show when={coordinates()}>
        <p class="coordinates" aria-label={t("graphics.coordinates")}>
          {coordinates()}
        </p>
      </Show>
      <Show when={failure()}>
        <p class="error overlay" role="alert">
          {failure()}
        </p>
      </Show>
    </div>
  );
}
