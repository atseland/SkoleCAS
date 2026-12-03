// --- custom tools ---
import { toolTitle } from "../customTools";
import { createEffect, createMemo, createSignal, onCleanup, onMount, Show } from "solid-js";
import { patterned, type A11yObject } from "../a11y";
import { api, type DrawItem, type DrawList, type Vec2, type ViewId } from "../api";
import { t } from "../i18n";
import { app, tool } from "../layout";
import { docSettings, ratioOf } from "../prefs";
import { prefsApi } from "../prefsApi";
import {
  render,
  SLIDER_PX,
  sliderGeometry,
  toScreen,
  toWorld,
  type Camera,
  type Size,
} from "../render";
import { openProperties } from "../selection";
import {
  documentState,
  change,
  fail,
  latest,
  newGesture,
  objects,
  pauseAll,
  redo,
  release,
  revision,
  undo,
} from "../state";
import { colors } from "../theme";
import { click, picked, pickObject } from "../tools";
import { setVisibleRange } from "../view";
import { cameraFor, cameras, HOME, pending, setPending, sizes, viewportOf } from "../viewstate";
import A11yNavigator from "./A11yNavigator";
import GraphicsTexts from "./GraphicsTexts";
import Icon from "./Icon";
// --- dynamics ---
import TraceControls from "./TraceControls";

const MIN_SCALE = 1e-9;
const MAX_SCALE = 1e9;
const ZOOM_STEP = 1.4;
/** Hvor nær pekeren må være et punkt, i piksler. */
const HIT_RADIUS = 14;
/** Beveger pekeren seg lenger enn dette med et verktøy valgt, er det panorering og ikke klikk. */
const CLICK_SLOP = 5;
const NOTHING: DrawList = { items: [] };

type PointItem = Extract<DrawItem, { type: "point" | "marker" }>;
type SliderItem = Extract<DrawItem, { type: "slider" }>;
type TextItem = Extract<DrawItem, { type: "textBox" }>;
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

export default function GraphicsView(props: { view: ViewId }) {
  let canvas!: HTMLCanvasElement;
  const [base, setCamera] = cameras[props.view];
  // Målestokken loddrett følger dokumentets innstillinger.
  const camera = createMemo<Camera>(() => ({ ...base(), ratio: ratioOf(props.view) }));
  const [size, setSize] = createSignal<Size>({ width: 0, height: 0 });
  // Et lagret utsnitt settes når visningen har fått en størrelse.
  createEffect(() => {
    const saved = pending()[props.view];
    const s = size();
    if (!saved || s.width < 1) return;
    setCamera(cameraFor(saved, s));
    setPending(({ [props.view]: _, ...rest }) => rest);
  });
  const [list, setList] = createSignal<DrawList>({ items: [] });
  const [failure, setFailure] = createSignal<string>();
  const [cursor, setCursor] = createSignal<Vec2>();
  const [hover, setHover] = createSignal<PointItem>();
  const [selected, setSelected] = createSignal<number | null>(null);
  // --- a11y --- Oppsummeringen av visningen, laget i Rust.
  const [summary, setSummary] = createSignal("");
  let enterList: (() => void) | undefined;
  const [preview, setPreview] = createSignal<DrawList>(NOTHING);
  const pointers = new Map<number, Vec2>();
  let drag: Drag | undefined;
  let requested = 0;
  let shown = 0;

  const move = latest((id: number, x: number, y: number, units: number, gesture: number) =>
    api.movePoint(id, x, y, units, gesture),
  );
  const moveObject = latest((id: number, dx: number, dy: number, gesture: number) =>
    api.dragObject(id, dx, dy, gesture),
  );

  const viewport = viewportOf;
  const moveWidget = latest((id: number, x: number, y: number, gesture: number) =>
    prefsApi.moveSlider(id, x, y, gesture),
  );
  const slide = latest((id: number, value: number, gesture: number) =>
    api.setSlider(id, value, gesture),
  );

  // Gummistrikken: bare det nyeste pekerstedet spørres om.
  let wanted: Vec2 | undefined;
  let asking = false;
  async function rubberBand(at: Vec2 | undefined) {
    wanted = at;
    if (asking) return;
    asking = true;
    while (wanted) {
      const [x, y] = wanted;
      const active = tool();
      wanted = undefined;
      try {
        const next = await api.toolPreview(active, viewport(camera(), size()), x, y);
        if (active === tool() && cursor()) setPreview(next);
      } catch (reason) {
        fail(reason);
      }
    }
    asking = false;
  }
  // Skissen gjelder ikke lenger når verktøyet eller innholdet endres.
  createEffect(() => {
    tool();
    revision();
    setPreview(NOTHING);
  });

  // Ny tegneliste når utsnittet eller innholdet endres. Eldre svar enn det viste forkastes.
  createEffect(() => {
    const cam = camera();
    const s = size();
    revision();
    if (s.width < 1 || s.height < 1) return;
    const next = viewport(cam, s);
    setVisibleRange([next.xmin, next.xmax]);
    const sequence = ++requested;
    api
      .drawList(props.view, next)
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
    const sketch = preview();
    docSettings();
    const highlight = new Set(picked());
    for (const id of [hover()?.object, selected()]) if (id != null) highlight.add(id);
    colors();
    const ratio = window.devicePixelRatio || 1;
    const width = Math.round(s.width * ratio);
    const height = Math.round(s.height * ratio);
    if (canvas.width !== width) canvas.width = width;
    if (canvas.height !== height) canvas.height = height;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    render(ctx, [patterned(current), sketch], cam, s, ratio, highlight);
  });

  // --- a11y ---
  const visible = () => (size().width >= 1 ? viewport(camera(), size()) : undefined);

  /** Et klikk i punktet `(x, y)` skrevet inn med tastaturet. */
  function toolAt(x: number, y: number, object: number | null = null) {
    const { xmin, xmax } = viewport(camera(), size());
    click({
      app: app(),
      tool: tool(),
      view: props.view,
      x,
      y,
      unitsPerPx: 1 / camera().scale,
      object,
      xRange: [xmin, xmax],
    });
  }

  async function moveBy(object: A11yObject, [dx, dy]: [number, number, number], unit: number) {
    const at = object.position;
    await change(
      at
        ? api.movePoint(object.id, at[0] + dx, at[1] + dy, unit, newGesture())
        : api.dragObject(object.id, dx, dy, newGesture()),
    );
  }
  // --- /a11y ---

  const position = (event: { clientX: number; clientY: number }): Vec2 => {
    const box = canvas.getBoundingClientRect();
    return [event.clientX - box.left, event.clientY - box.top];
  };

  const points = () =>
    list().items.filter((i): i is PointItem => i.type === "point" || i.type === "marker");

  /** Verdien knotten får når pekeren er i `at`; motoren runder til steget. */
  function slideTo(item: SliderItem, at: Vec2, gesture: number) {
    const { x } = sliderGeometry(item, camera(), size());
    const share = Math.min(1, Math.max(0, (at[0] - x) / SLIDER_PX));
    void slide(item.object, item.min + share * (item.max - item.min), gesture);
  }

  /** Grip en glider eller tekst under pekeren. */
  function grabWidget(at: Vec2, world: Vec2): boolean {
    for (const item of list().items) {
      if (item.type === "slider") {
        const { x, y, knob } = sliderGeometry(item, camera(), size());
        const within = at[0] >= x - HIT_RADIUS && at[0] <= x + SLIDER_PX + HIT_RADIUS;
        const onTrack = within && Math.abs(at[1] - y) <= 9;
        if (onTrack || Math.hypot(at[0] - knob, at[1] - y) <= HIT_RADIUS) {
          pauseAll();
          const gesture = newGesture();
          drag = { type: "value", item, gesture };
          slideTo(item, at, gesture);
          return true;
        }
        // Teksten over sporet er håndtaket som flytter hele feltet.
        if (within && !item.fixed && at[1] < y && at[1] > y - 30) {
          drag = {
            type: "widget",
            id: item.object,
            gesture: newGesture(),
            offset: [item.pos[0] - world[0], item.pos[1] - world[1]],
          };
          return true;
        }
      } else if (item.type === "textBox" && item.draggable && overText(item, at)) {
        drag = { type: "object", id: item.object, gesture: newGesture(), start: world };
        setSelected(item.object);
        return true;
      }
    }
    return false;
  }

  function overText(item: TextItem, at: Vec2): boolean {
    const [x, y] = toScreen(camera(), size(), item.pos);
    const height = item.style.pointSize;
    const width = Math.max(24, item.plain.length * height * 0.55);
    return at[0] >= x && at[0] <= x + width && at[1] >= y - height && at[1] <= y + 5;
  }

  /** Høyreklikk på et objekt viser egenskapene. */
  async function contextMenu(event: MouseEvent) {
    event.preventDefault();
    const at = position(event);
    const text = list().items.find(
      (i): i is TextItem => i.type === "textBox" && overText(i, at),
    );
    const slider = list().items.find((i): i is SliderItem => {
      if (i.type !== "slider") return false;
      const { x, y } = sliderGeometry(i, camera(), size());
      return at[0] >= x - 8 && at[0] <= x + SLIDER_PX + 8 && Math.abs(at[1] - y) <= 24;
    });
    let id = pointAt(at)?.object ?? text?.object ?? slider?.object;
    if (id == null) {
      const [x, y] = toWorld(camera(), size(), at);
      try {
        id = (await api.pick(x, y, 1 / camera().scale))?.id;
      } catch (reason) {
        fail(reason);
      }
    }
    if (id != null) openProperties(id);
  }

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
    setCamera({ ...cam, cx: cam.cx - dx / cam.scale, cy: cam.cy + dy / (cam.scale * (cam.ratio ?? 1)) });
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
      letGo();
      drag = undefined;
      return;
    }
    if (tool() !== "move") {
      drag = { type: "click", x: at[0], y: at[1] };
      return;
    }
    const world = toWorld(camera(), size(), at);
    if (grabWidget(at, world)) return;
    const hit = pointAt(at);
    if (hit?.draggable && hit.object !== null) {
      pauseAll();
      setSelected(hit.object);
      drag = {
        type: "point",
        id: hit.object,
        gesture: newGesture(),
        offset: [hit.pos[0] - world[0], hit.pos[1] - world[1]],
      };
      return;
    }
    // Linjer, sirkler og mangekanter finnes av motoren.
    const pending: Drag = { type: "pick", x: at[0], y: at[1] };
    drag = pending;
    api
      .pick(world[0], world[1], 1 / camera().scale)
      .then((found) => {
        setSelected(found?.id ?? null);
        if (drag !== pending) return;
        if (found?.draggable && !found.point) {
          pauseAll();
          drag = { type: "object", id: found.id, gesture: newGesture(), start: world };
        } else drag = { type: "pan", x: at[0], y: at[1] };
      })
      .catch(fail);
  }

  function pointerMove(event: PointerEvent) {
    const at = position(event);
    const world = toWorld(camera(), size(), at);
    setCursor(world);
    const previous = pointers.get(event.pointerId);
    if (tool() !== "move") void rubberBand(world);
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
    } else if (drag?.type === "click") {
      if (Math.hypot(at[0] - drag.x, at[1] - drag.y) > CLICK_SLOP) {
        pan(at[0] - drag.x, at[1] - drag.y);
        drag = { type: "pan", x: at[0], y: at[1] };
      }
    } else if (drag?.type === "pan") {
      pan(at[0] - drag.x, at[1] - drag.y);
      drag = { type: "pan", x: at[0], y: at[1] };
    } else if (drag?.type === "point") {
      void move(drag.id, world[0] + drag.offset[0], world[1] + drag.offset[1], 1 / camera().scale, drag.gesture);
    } else if (drag?.type === "object") {
      void moveObject(drag.id, world[0] - drag.start[0], world[1] - drag.start[1], drag.gesture);
    } else if (drag?.type === "value") {
      slideTo(drag.item, at, drag.gesture);
    } else if (drag?.type === "widget") {
      void moveWidget(drag.id, world[0] + drag.offset[0], world[1] + drag.offset[1], drag.gesture);
    }
    pointers.set(event.pointerId, at);
  }

  function pointerUp(event: PointerEvent) {
    if (drag?.type === "click" && pointers.has(event.pointerId)) {
      const [x, y] = toWorld(camera(), size(), [drag.x, drag.y]);
      toolAt(x, y, pointAt([drag.x, drag.y])?.object ?? null);
    }
    pointerEnd(event);
  }

  function pointerEnd(event: PointerEvent) {
    pointers.delete(event.pointerId);
    letGo();
    drag = undefined;
  }

  // --- ytelse ---
  /** Bevegelsen som pågår, er sluppet. */
  function letGo() {
    if (drag?.type === "point") void release(move, drag.gesture);
    else if (drag?.type === "object") void release(moveObject, drag.gesture);
    else if (drag?.type === "value") void release(slide, drag.gesture);
    else if (drag?.type === "widget") void release(moveWidget, drag.gesture);
  }
  // --- /ytelse ---

  function keys(event: KeyboardEvent) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    // --- a11y --- Menytasten viser egenskapene til det valgte objektet, som høyreklikk.
    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
      const chosen = selected();
      if (chosen !== null) openProperties(chosen);
      event.preventDefault();
      return;
    }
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
        const gesture = newGesture();
        void move(point.object!, x, y, units, gesture);
        void release(move, gesture);
      }
    } else if (arrow) {
      pan(-arrow[0] * 40, -arrow[1] * 40);
    } else if (event.key === "+" || event.key === "=") zoom(ZOOM_STEP);
    else if (event.key === "-") zoom(1 / ZOOM_STEP);
    else if (event.key === "Home" || event.key === "0") setCamera(HOME);
    else if (event.key.toLowerCase() === "n") {
      const ids = points().map((p) => p.object);
      if (ids.length) setSelected(ids[(ids.indexOf(selected()) + 1) % ids.length]);
    } else if (event.key === "Enter") {
      // --- a11y --- Enter går til objektlisten, eller gir verktøyet det valgte objektet.
      const chosen = selected();
      const vp = visible();
      if (tool() !== "move" && chosen !== null && vp) pickObject(chosen, vp);
      else enterList?.();
    } else if (event.key === "Escape" && tool() === "move") {
      setSelected(null);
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
      if (width >= 1 && height >= 1) sizes[props.view][1]({ width, height });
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
        aria-label={t("a11y.canvas")}
        aria-describedby={`${props.view}-description`}
        style={{
          cursor: hover()?.draggable ? "move" : tool() === "move" ? "grab" : "crosshair",
        }}
        onPointerDown={pointerDown}
        onPointerMove={pointerMove}
        onPointerUp={pointerUp}
        onPointerCancel={pointerEnd}
        onLostPointerCapture={pointerEnd}
        onPointerLeave={() => {
          setCursor(undefined);
          setHover(undefined);
          wanted = undefined;
          setPreview(NOTHING);
        }}
        onKeyDown={keys}
        onContextMenu={(event) => void contextMenu(event)}
      />
      <GraphicsTexts list={list()} camera={camera()} size={size()} />
      <p id={`${props.view}-description`} class="visually-hidden">
        {summary()}
        <Show when={selectedText()}>{(text) => ` ${t("graphics.selected", { text: text() })}`}</Show>
      </p>
      <A11yNavigator
        view={props.view}
        viewport={visible}
        selected={selected}
        onSelect={setSelected}
        onPick={(id) => {
          const vp = visible();
          if (vp) pickObject(id, vp);
        }}
        onPoint={(x, y) => toolAt(x, y)}
        onMove={moveBy}
        onSummary={setSummary}
        register={(enter) => (enterList = enter)}
      />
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
      {/* --- dynamics --- */}
      <TraceControls shown={list().items.some((i) => i.type === "dots" || i.type === "ghost")} />
      <Show when={tool() !== "move"}>
        <p class="active-tool" role="status">
          {t("graphics.activeTool", { tool: toolTitle(tool()) })}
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
