// 3D-visningen: kamera, pekere, tastatur og verktøy. Innholdet regnes ut av motoren og tegnes av
// `space/renderer.ts`.
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show } from "solid-js";
import { reducedMotion, type A11yObject } from "../a11y";
import type { Vec2, Viewport } from "../api";
import { arrowNav } from "../focus";
import { t, type Key } from "../i18n";
import { app, PRESETS, setTool, tool } from "../layout";
import {
  clampElevation,
  clampHalf,
  outward,
  screenAxes,
  standard,
  viewBox,
  type StandardView,
} from "../space/camera";
import { orbit, setOrbit, setSpaceSize } from "../space/orbit";
import { SpaceRenderer, type Hit, type LabelItem, type PointItem } from "../space/renderer";
import { spaceApi, type Quality, type Scene, type Vec3 } from "../spaceApi";
import {
  change,
  documentState,
  fail,
  latest,
  newGesture,
  release,
  objects,
  pauseAll,
  redo,
  revision,
  undo,
} from "../state";
import "../styles/space.css";
import { colors } from "../theme";
import { apply, needsValue, picked } from "../tools";
import { track } from "../transport";
import A11yNavigator from "./A11yNavigator";
import Icon from "./Icon";

const ZOOM_STEP = 1.3;
const TURN_STEP = Math.PI / 36;
/** Radianer per piksel når bakgrunnen dras. */
const TURN_PER_PX = 0.008;
/** Beveger pekeren seg lenger enn dette, er det ikke lenger et klikk. */
const CLICK_SLOP = 5;
/** Hvor lenge det må være stille før scenen lages i full oppløsning. */
const SETTLE_MS = 220;
/** Radianer i sekundet når visningen roterer av seg selv. */
const SPIN_SPEED = 0.5;
const VIEWS: StandardView[] = ["standard", "top", "front", "side"];

type Drag =
  /** Bakgrunnen dras: roter eller panorer. `clicked` er sant til pekeren har flyttet seg. */
  | { type: "orbit" | "pan"; start: Vec2; clicked: boolean; hit?: Hit }
  | {
      type: "point";
      id: number;
      gesture: number;
      pos: Vec3;
      /** Dras punktet loddrett akkurat nå? */
      vertical: boolean;
      offset: Vec3;
      last: Vec2;
    };

export default function SpaceView() {
  let canvas!: HTMLCanvasElement;
  let container!: HTMLDivElement;
  let overlay!: HTMLDivElement;
  let view: SpaceRenderer | undefined;
  const [ready, setReady] = createSignal(false);
  const [size, setSize] = createSignal({ width: 0, height: 0 });
  const [content, setContent] = createSignal<{ scene: Scene; quality: Quality; revision: number }>();
  const [failure, setFailure] = createSignal<string>();
  const [selected, setSelected] = createSignal<number | null>(null);
  const [hover, setHover] = createSignal<Hit>();
  const [spinning, setSpinning] = createSignal(false);
  // --- a11y --- Oppsummeringen av visningen, laget i Rust.
  const [summary, setSummary] = createSignal("");
  let enterList: (() => void) | undefined;
  /** Øker når et verktøy har fått et klikk, så punktene det venter med vises. */
  const [clicks, setClicks] = createSignal(0);
  const pointers = new Map<number, Vec2>();
  let drag: Drag | undefined;

  // ---- Henting av scenen ------------------------------------------------------------------------

  // Én forespørsel om gangen; bare det nyeste ønsket sendes.
  let wanted: Quality | undefined;
  let loading = false;
  async function load(quality: Quality) {
    wanted = quality;
    if (loading) return;
    loading = true;
    while (wanted) {
      const next: Quality = wanted;
      wanted = undefined;
      const at = revision();
      try {
        const scene = await spaceApi.scene(viewBox(orbit()), next);
        setContent({ scene, quality: next, revision: at });
        setFailure(undefined);
      } catch (reason) {
        setFailure(t("engine.failed", { reason: String(reason) }));
      }
    }
    loading = false;
  }

  // Boksen endres bare ved zoom og panorering; rotasjon trenger ingen ny scene.
  const box = createMemo(() => JSON.stringify(viewBox(orbit())));
  let settle: ReturnType<typeof setTimeout> | undefined;
  // --- e2e --- Den utsatte hentingen regnes som underveis.
  let settling: (() => void) | undefined;
  const unsettle = () => {
    clearTimeout(settle);
    settling?.();
  };
  // --- /e2e ---
  createEffect(
    on([box, revision, clicks, tool], () => {
      unsettle();
      void load("coarse");
      settling = track();
      settle = setTimeout(() => {
        void load("fine");
        settling?.();
      }, SETTLE_MS);
    }),
  );
  onCleanup(unsettle);

  // ---- Tegning --------------------------------------------------------------------------------

  const color = (name: string) => {
    if (!name.startsWith("--")) return name;
    const css = getComputedStyle(container);
    return css.getPropertyValue(name).trim() || css.color;
  };

  let frame = 0;
  function redraw() {
    frame ||= requestAnimationFrame(() => {
      frame = 0;
      if (!view) return;
      view.render(orbit());
      placeOverlay();
    });
  }

  interface Mark {
    element: HTMLElement;
    pos: Vec3;
  }
  let marks: Mark[] = [];

  /** Tekstene og punktmerkene ligger som vanlige elementer over lerretet. */
  function buildOverlay(labels: LabelItem[], points: PointItem[]) {
    const element = (className: string, pos: Vec3, text: string, tint: string) => {
      const node = document.createElement("span");
      node.className = className;
      node.textContent = text;
      node.style.color = color(tint);
      return { element: node, pos };
    };
    marks = labels.map((l) => element("space-label", l.pos, l.text, l.style.color));
    for (const p of points) {
      const mark = element("space-point", p.pos, p.label ?? "", p.style.color);
      if (p.object !== null) mark.element.dataset.object = String(p.object);
      if (p.draggable) mark.element.dataset.draggable = "";
      marks.push(mark);
    }
    overlay.replaceChildren(...marks.map((m) => m.element));
  }

  function placeOverlay() {
    if (!view) return;
    for (const { element, pos } of marks) {
      const at = view.project(pos);
      element.hidden = !at.visible;
      element.style.transform = `translate(${at.x}px, ${at.y}px)`;
    }
  }

  createEffect(() => {
    const current = content();
    colors();
    if (!ready() || !view || !current) return;
    // Temaet slår gjennom i CSS før fargene leses.
    queueMicrotask(() => {
      if (!view) return;
      view.setContent(current.scene, color);
      buildOverlay(view.labels, view.points);
      redraw();
    });
  });

  createEffect(() => {
    const highlight = new Set(picked());
    for (const id of [hover()?.object, selected()]) if (id != null) highlight.add(id);
    content();
    if (!ready() || !view) return;
    queueMicrotask(() => {
      view?.highlight(highlight);
      redraw();
    });
  });

  createEffect(() => {
    orbit();
    const { width, height } = size();
    if (!ready() || !view || width < 1) return;
    view.resize(width, height, window.devicePixelRatio || 1);
    redraw();
  });

  createEffect(() => {
    if (!spinning()) return;
    let previous: number | undefined;
    let tick = requestAnimationFrame(function step(now) {
      // --- a11y --- Med mindre bevegelse roteres visningen i rolige hopp, ett i sekundet.
      if (reducedMotion() && previous !== undefined && now - previous < 1000) {
        tick = requestAnimationFrame(step);
        return;
      }
      const longest = reducedMotion() ? 1 : 0.1;
      const elapsed = previous === undefined ? 0 : Math.min(longest, (now - previous) / 1000);
      previous = now;
      setOrbit((o) => ({ ...o, azimuth: o.azimuth + elapsed * SPIN_SPEED }));
      tick = requestAnimationFrame(step);
    });
    onCleanup(() => cancelAnimationFrame(tick));
  });

  // ---- Bevegelser -----------------------------------------------------------------------------

  const turn = (azimuth: number, elevation: number) =>
    setOrbit((o) => ({
      ...o,
      azimuth: o.azimuth + azimuth,
      elevation: clampElevation(o.elevation + elevation),
    }));

  const zoom = (factor: number) => setOrbit((o) => ({ ...o, half: clampHalf(o.half / factor) }));

  /** Flytt boksen så innholdet følger `(dx, dy)` piksler på skjermen. */
  function pan(dx: number, dy: number) {
    if (!view) return;
    const o = orbit();
    const units = view.unitsPerPx(o.center);
    const { right, up } = screenAxes(o);
    const center = o.center.map((c, i) => c - right[i] * dx * units + up[i] * dy * units) as Vec3;
    setOrbit({ ...o, center });
  }

  function show(next: StandardView) {
    setSpinning(false);
    setOrbit((o) => standard(next, o));
  }

  const move = latest((id: number, pos: Vec3, units: number, gesture: number) =>
    spaceApi.movePoint(id, pos, units, gesture),
  );

  /** Planet punktet dras i: vannrett, eller loddrett mot kameraet når `vertical`. */
  function dragPlane(vertical: boolean): Vec3 {
    const [x, y] = outward(orbit());
    if (!vertical) return [0, 0, 1];
    return Math.hypot(x, y) > 0.2 ? [x, y, 0] : [0, 1, 0];
  }

  function startOffset(pos: Vec3, at: Vec2, vertical: boolean): Vec3 {
    const hit = view?.meet(at[0], at[1], pos, dragPlane(vertical));
    return hit ? (pos.map((p, i) => p - hit[i]) as Vec3) : [0, 0, 0];
  }

  function dragPoint(current: Extract<Drag, { type: "point" }>, at: Vec2, vertical: boolean) {
    if (!view) return;
    if (vertical !== current.vertical) {
      current.vertical = vertical;
      current.offset = startOffset(current.pos, current.last, vertical);
    }
    const units = view.unitsPerPx(current.pos);
    const hit = view.meet(at[0], at[1], current.pos, dragPlane(vertical));
    const next: Vec3 = [...current.pos];
    if (hit) {
      const target = hit.map((h, i) => h + current.offset[i]);
      if (vertical) next[2] = target[2];
      else [next[0], next[1]] = [target[0], target[1]];
    } else {
      // Sett langs planet: følg pekeren i skjermretningene i stedet.
      const { right, up } = screenAxes(orbit());
      const [dx, dy] = [at[0] - current.last[0], at[1] - current.last[1]];
      if (vertical) next[2] -= dy * units;
      else {
        next[0] += (right[0] * dx - up[0] * dy) * units;
        next[1] += (right[1] * dx - up[1] * dy) * units;
      }
    }
    current.pos = next;
    current.last = at;
    void move(current.id, next, units, current.gesture);
  }

  // ---- Verktøy ----------------------------------------------------------------------------------

  let sending: Promise<unknown> = Promise.resolve();
  function useTool(object: number | null, at?: Vec2, typed?: Vec2) {
    if (needsValue()) return;
    const active = tool();
    const o = orbit();
    const ground = typed
      ? ([typed[0], typed[1], 0] as Vec3)
      : at && view?.meet(at[0], at[1], [o.center[0], o.center[1], 0], [0, 0, 1]);
    // Treff langt utenfor boksen er nesten alltid et klikk mot horisonten.
    const inside =
      ground && (typed || [0, 1].every((i) => Math.abs(ground[i] - o.center[i]) <= o.half * 1.5));
    const click = {
      tool: active,
      object,
      ground: inside ? ([ground[0], ground[1]] as Vec2) : null,
      unitsPerPx: view?.unitsPerPx(inside ? ground : o.center) ?? 0.01,
    };
    sending = sending
      .then(async () => {
        await apply(await spaceApi.toolClick(click));
        setClicks((n) => n + 1);
      })
      .catch(fail);
  }

  // ---- Pekere ---------------------------------------------------------------------------------

  const position = (event: { clientX: number; clientY: number }): Vec2 => {
    const area = canvas.getBoundingClientRect();
    return [event.clientX - area.left, event.clientY - area.top];
  };

  function pointerDown(event: PointerEvent) {
    if (event.button > 2) return;
    canvas.setPointerCapture(event.pointerId);
    canvas.focus({ preventScroll: true });
    const at = position(event);
    pointers.set(event.pointerId, at);
    setSpinning(false);
    if (pointers.size > 1) {
      if (drag?.type === "point") void release(move, drag.gesture);
      drag = undefined;
      return;
    }
    const hit = view?.pick(...at);
    if (event.button === 0 && tool() === "move" && hit?.point?.draggable) {
      pauseAll();
      setSelected(hit.object);
      drag = {
        type: "point",
        id: hit.object,
        gesture: newGesture(),
        pos: [...hit.point.pos],
        vertical: event.shiftKey,
        offset: startOffset(hit.point.pos, at, event.shiftKey),
        last: at,
      };
      return;
    }
    const panning = event.button !== 0 || event.shiftKey;
    drag = { type: panning ? "pan" : "orbit", start: at, clicked: event.button === 0, hit };
  }

  function pointerMove(event: PointerEvent) {
    const at = position(event);
    const previous = pointers.get(event.pointerId);
    if (!previous) {
      setHover(view?.pick(...at));
      return;
    }
    const [dx, dy] = [at[0] - previous[0], at[1] - previous[1]];
    if (pointers.size === 2) {
      const other = [...pointers].find(([id]) => id !== event.pointerId)![1];
      const before = Math.hypot(previous[0] - other[0], previous[1] - other[1]);
      const after = Math.hypot(at[0] - other[0], at[1] - other[1]);
      pan(dx / 2, dy / 2);
      if (before > 0 && after > 0) zoom(after / before);
    } else if (drag?.type === "point") {
      dragPoint(drag, at, event.shiftKey);
    } else if (drag) {
      if (drag.clicked && Math.hypot(at[0] - drag.start[0], at[1] - drag.start[1]) <= CLICK_SLOP) {
        return;
      }
      drag.clicked = false;
      if (drag.type === "pan") pan(dx, dy);
      else turn(-dx * TURN_PER_PX, dy * TURN_PER_PX);
    }
    pointers.set(event.pointerId, at);
  }

  function pointerUp(event: PointerEvent) {
    if (drag && drag.type !== "point" && drag.clicked && pointers.has(event.pointerId)) {
      if (tool() === "move") setSelected(drag.hit?.object ?? null);
      else useTool(drag.hit?.object ?? null, drag.start);
    }
    pointerEnd(event);
  }

  function pointerEnd(event: PointerEvent) {
    pointers.delete(event.pointerId);
    if (drag?.type === "point") void release(move, drag.gesture);
    drag = undefined;
  }

  function wheel(event: WheelEvent) {
    event.preventDefault();
    const lines = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : 1;
    const speed = event.ctrlKey ? 0.01 : 0.0015;
    zoom(Math.exp(-event.deltaY * lines * speed));
  }

  // ---- Tastatur -------------------------------------------------------------------------------

  const points = () =>
    (content()?.scene.items ?? []).filter(
      (i): i is PointItem => i.type === "point" && i.object !== null,
    );

  /** Flytt det valgte punktet ett hakk; `false` hvis det ikke kan flyttes. */
  function nudge(delta: Vec3): boolean {
    const point = points().find((p) => p.object === selected() && p.draggable);
    if (!point || !view) return false;
    const units = view.unitsPerPx(point.pos);
    const step = 10 * units;
    const next = point.pos.map((p, i) => p + delta[i] * step) as Vec3;
    const gesture = newGesture();
    void move(point.object!, next, units, gesture);
    void release(move, gesture);
    return true;
  }

  function keys(event: KeyboardEvent) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const arrows: Record<string, Vec2> = {
      ArrowLeft: [-1, 0],
      ArrowRight: [1, 0],
      ArrowUp: [0, 1],
      ArrowDown: [0, -1],
    };
    const arrow = arrows[event.key];
    if (arrow && event.shiftKey) {
      if (!nudge([arrow[0], arrow[1], 0])) pan(arrow[0] * 40, -arrow[1] * 40);
    } else if (arrow) {
      turn(arrow[0] * TURN_STEP, arrow[1] * TURN_STEP);
    } else if (event.key === "PageUp" || event.key === "PageDown") {
      const up = event.key === "PageUp" ? 1 : -1;
      if (!nudge([0, 0, up])) pan(0, up * 40);
    } else if (event.key === "+" || event.key === "=") zoom(ZOOM_STEP);
    else if (event.key === "-") zoom(1 / ZOOM_STEP);
    else if (event.key === "Home" || event.key === "0") show("standard");
    else if (event.key.toLowerCase() === "n") {
      const ids = points().map((p) => p.object!);
      if (ids.length) setSelected(ids[(ids.indexOf(selected()!) + 1) % ids.length]);
    } else if (event.key === "Enter" && tool() !== "move" && selected() !== null) {
      useTool(selected());
    } else if (event.key === "Enter") {
      enterList?.();
    } else if (event.key === "Escape" && tool() === "move" && selected() !== null) {
      setSelected(null);
    } else return;
    event.preventDefault();
  }

  // ---- Beskrivelse ----------------------------------------------------------------------------

  // --- a11y --- Utsnittet motoren får: boksen sett ovenfra, med rutesteg på én enhet.
  const box2d = (): Viewport => {
    const { center, half } = orbit();
    return {
      xmin: center[0] - half,
      xmax: center[0] + half,
      ymin: center[1] - half,
      ymax: center[1] + half,
      widthPx: 960,
      heightPx: 960,
    };
  };

  async function moveBy(object: A11yObject, delta: [number, number, number], unit: number) {
    const at = object.position;
    if (!at || at.length < 2) return;
    const next = [at[0] + delta[0], at[1] + delta[1], (at[2] ?? 0) + delta[2]] as Vec3;
    await change(spaceApi.movePoint(object.id, next, unit, newGesture()));
  }

  const selectedText = () => objects().find((o) => o.id === selected())?.text;

  const meshes = () => content()?.scene.items.filter((i) => i.type === "mesh").length ?? 0;
  const tools = () => (app() === "threeD" ? PRESETS.threeD.tools.flatMap((g) => g.tools) : []);

  onMount(() => {
    try {
      view = new SpaceRenderer(canvas);
      setReady(true);
    } catch {
      setFailure(t("space.noWebgl"));
    }
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      setSize({ width, height });
      // --- export ---
      if (width >= 1 && height >= 1) setSpaceSize({ width, height });
    });
    observer.observe(container);
    // WebKit melder klyp på styreflaten som egne hendelser.
    let pinch = 1;
    const gesture = (event: Event) => {
      event.preventDefault();
      const scale = (event as Event & { scale: number }).scale;
      if (event.type === "gesturechange") zoom(scale / pinch);
      pinch = event.type === "gesturestart" ? 1 : scale;
    };
    canvas.addEventListener("wheel", wheel, { passive: false });
    canvas.addEventListener("gesturestart", gesture);
    canvas.addEventListener("gesturechange", gesture);
    onCleanup(() => {
      observer.disconnect();
      canvas.removeEventListener("wheel", wheel);
      canvas.removeEventListener("gesturestart", gesture);
      canvas.removeEventListener("gesturechange", gesture);
      cancelAnimationFrame(frame);
      view?.dispose();
      view = undefined;
    });
  });

  return (
    <div class="space-view">
      <Show when={tools().length > 0}>
        <div class="space-tools" role="toolbar" aria-label={t("space.tools")} onKeyDown={arrowNav}>
          <For each={tools()}>
            {(id) => (
              <button
                type="button"
                class="icon-button"
                aria-pressed={tool() === id}
                aria-label={t(`tool.${id}` as Key)}
                title={t(`tool.${id}` as Key)}
                onClick={() => setTool(id)}
              >
                <Icon name={id} />
              </button>
            )}
          </For>
        </div>
      </Show>
      <div class="space-views" role="toolbar" aria-label={t("space.views")} onKeyDown={arrowNav}>
        <For each={VIEWS}>
          {(id) => (
            <button type="button" onClick={() => show(id)}>
              {t(`space.view.${id}`)}
            </button>
          )}
        </For>
        <button type="button" aria-pressed={spinning()} onClick={() => setSpinning((s) => !s)}>
          {t("space.spin")}
        </button>
      </div>
      <div
        ref={container}
        class="space"
        data-quality={content()?.quality}
        data-revision={content()?.revision}
        data-meshes={meshes()}
        data-azimuth={orbit().azimuth.toFixed(3)}
        data-elevation={orbit().elevation.toFixed(3)}
        data-half={orbit().half.toFixed(3)}
      >
        <canvas
          ref={canvas}
          tabindex="0"
          role="application"
          aria-label={t("a11y.canvas3d")}
          aria-describedby="space-description"
          style={{
            cursor: hover()?.point?.draggable && tool() === "move" ? "move" : tool() === "move" ? "grab" : "crosshair",
          }}
          onPointerDown={pointerDown}
          onPointerMove={pointerMove}
          onPointerUp={pointerUp}
          onPointerCancel={pointerEnd}
          onLostPointerCapture={pointerEnd}
          onPointerLeave={() => setHover(undefined)}
          onContextMenu={(e) => e.preventDefault()}
          onKeyDown={keys}
        />
        <div ref={overlay} class="space-overlay" aria-hidden="true" />
        <p id="space-description" class="visually-hidden">
          {summary()}
          <Show when={selectedText()}>{(text) => ` ${t("space.selected", { text: text() })}`}</Show>
        </p>
        <A11yNavigator
          view="graphics3d"
          viewport={box2d}
          selected={selected}
          onSelect={setSelected}
          onPick={(id) => useTool(id)}
          onPoint={(x, y) => useTool(null, undefined, [x, y])}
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
            aria-label={t("space.rotateLeft")}
            title={t("space.rotateLeft")}
            onClick={() => turn(-3 * TURN_STEP, 0)}
          >
            ⟲
          </button>
          <button
            type="button"
            class="icon-button"
            aria-label={t("space.rotateRight")}
            title={t("space.rotateRight")}
            onClick={() => turn(3 * TURN_STEP, 0)}
          >
            ⟳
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
        <Show when={tool() !== "move" && tools().includes(tool())}>
          <p class="space-hint" role="status">
            {t(`space.hint.${tool()}` as Key)}
          </p>
        </Show>
        <Show when={failure()}>
          <p class="error overlay" role="alert">
            {failure()}
          </p>
        </Show>
      </div>
    </div>
  );
}
