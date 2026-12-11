import { toolHint } from "../customTools";
import { createEffect, createMemo, createSignal, onSettled, Show } from "solid-js";
import { patterned, trackPatterns, type A11yObject } from "../a11y";
import { api, type Vec2, type ViewId } from "../api";
import { fitCanvas } from "../canvas";
import { listenZoom, localPoint } from "../canvasGestures";
import { cameraMotion } from "../graphics/camera";
import { drawListOf, rubberBand } from "../graphics/content";
import { regressionOverlay } from "../regression";
import { pointsOf, type PointItem } from "../graphics/hit";
import { graphicsKeys, ZOOM_STEP } from "../graphics/keys";
import { graphicsPointers } from "../graphics/pointer";
import { t } from "../i18n";
import { app, tool } from "../layout";
import { docSettings, ratioOf } from "../prefs";
import { render, type Camera, type Size } from "../render";
import { change, newGesture, objects } from "../state";
import { colors } from "../theme";
import { click, picked, pickObject } from "../tools";
import { marked } from "../selection";
import {
  cameraFor,
  cameras,
  fitRequests,
  HOME,
  pending,
  setFitRequests,
  setPending,
  sizes,
  viewportOf,
} from "../viewstate";
import { allToolsOpen, hasColumn } from "../geometryTools";
import A11yNavigator from "./A11yNavigator";
import AllTools from "./AllTools";
import AxisNames from "./AxisNames";
import GraphicsTexts from "./GraphicsTexts";
import ToolColumn from "./ToolColumn";
import ToolGuide from "./ToolGuide";
import TraceControls from "./TraceControls";
import ViewCorner from "./ViewCorner";

export default function GraphicsView(props: { view: ViewId }) {
  // oxlint-disable-next-line solid/reactivity -- fast per forekomst: Workspace gir «graphics» eller «graphics2» som tekst
  const view = props.view;
  let canvas!: HTMLCanvasElement;
  // Verktøykolonnen står i grafikken i CAS (der lager verktøyene rader).
  const columned = () => hasColumn() && view === "graphics";
  const [base, setCamera] = cameras[view];
  // Målestokken loddrett følger dokumentets innstillinger.
  const camera = createMemo<Camera>(() => ({ ...base(), ratio: ratioOf(view) }));
  const [size, setSize] = createSignal<Size>({ width: 0, height: 0 });
  // Et lagret utsnitt settes når visningen har fått en størrelse.
  createEffect(
    () => ({ saved: pending()[view], s: size() }),
    ({ saved, s }) => {
      if (!saved || s.width < 1) return;
      setCamera(cameraFor(saved, s));
      setPending(({ [view]: _, ...rest }) => rest);
    },
  );
  // Utsnitt som skal legges etter innholdet, venter også på størrelsen.
  createEffect(
    () => ({ waiting: fitRequests()[view], s: size() }),
    ({ waiting, s }) => {
      if (!waiting || s.width < 1 || s.height < 1) return;
      setFitRequests(({ [view]: _, ...rest }) => rest);
      waiting(s);
    },
  );
  const { list, failure } = drawListOf(view, camera, size);
  const sketch = rubberBand(camera, size);
  // Regresjonsvisningen: modellen stiplet og punktet som er valgt i tabellen.
  const regression = regressionOverlay(view, camera, size);
  const [cursor, setCursor] = createSignal<Vec2>();
  const [hover, setHover] = createSignal<PointItem>();
  const [selected, setSelected] = createSignal<number | null>(null);
  // Oppsummeringen av visningen, laget i Rust.
  const [summary, setSummary] = createSignal("");
  let enterList: (() => void) | undefined;

  // Tegner straks med gjeldende kamera, også mens neste tegneliste er underveis.
  createEffect(
    () => {
      docSettings();
      colors();
      // Merkede objekter (Ctrl/Cmd-klikk) vises med glorie, som det valgte.
      const highlight = new Set([...picked(), ...marked()]);
      for (const id of [hover()?.object, selected()]) if (id != null) highlight.add(id);
      // Mønstrene følger brukerens valg og fargene, så de spores her. `patterned` skriver det som
      // tegnes (`setDrawn`), og Solid 2 tillater ikke skriving i beregningen, så den kalles i
      // anvendelsen.
      trackPatterns();
      return {
        s: size(),
        cam: camera(),
        drawList: list(),
        preview: sketch.preview(),
        fitted: regression(),
        highlight,
      };
    },
    ({ s, cam, drawList, preview, fitted, highlight }) => {
      const current = patterned(drawList);
      const { ctx, ratio } = fitCanvas(canvas, s.width, s.height, true);
      if (!ctx) return;
      render(ctx, [current, preview, fitted], cam, s, ratio, highlight);
    },
  );

  const visible = () => (size().width >= 1 ? viewportOf(camera(), size()) : undefined);

  /** Et klikk i punktet `(x, y)`, med pekeren eller skrevet inn med tastaturet. */
  function toolAt(x: number, y: number, object: number | null = null) {
    const { xmin, xmax } = viewportOf(camera(), size());
    click({
      app: app(),
      tool: tool(),
      view: view,
      x,
      y,
      unitsPerPx: 1 / camera().scale,
      object,
      xRange: [xmin, xmax],
    });
  }

  /** Gi verktøyet et objekt valgt utenom pekeren; `false` før visningen har en størrelse. */
  function toolOn(object: number) {
    const vp = visible();
    if (!vp) return false;
    pickObject(object, vp);
    return undefined;
  }

  async function moveBy(object: A11yObject, [dx, dy]: [number, number, number], unit: number) {
    const at = object.position;
    await change(
      at
        ? api.movePoint(object.id, at[0] + dx, at[1] + dy, unit, newGesture())
        : api.dragObject(object.id, dx, dy, newGesture()),
    );
  }

  const { zoom, pan } = cameraMotion(
    (change) => setCamera((b) => change({ ...b, ratio: ratioOf(view) })),
    size,
  );
  const home = () => setCamera(HOME);

  const pointers = graphicsPointers({
    canvas: () => canvas,
    camera,
    size,
    list,
    pan,
    zoom,
    select: setSelected,
    hover: setHover,
    point: (world) => {
      setCursor(world);
      if (tool() !== "move") sketch.follow(world);
    },
    useTool: toolAt,
  });

  const keys = graphicsKeys({
    camera,
    points: () => pointsOf(list()),
    pan,
    zoom,
    home,
    selected,
    select: setSelected,
    useTool: toolOn,
    enterList: () => enterList?.(),
  });

  const coordinates = () => {
    const at = cursor();
    if (!at) return undefined;
    const decimals = list().pointerDecimals;
    return `(${at[0].toFixed(decimals)}, ${at[1].toFixed(decimals)})`;
  };

  const selectedText = () => objects().find((o) => o.id === selected())?.text;

  onSettled(() => {
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      setSize({ width, height });
      if (width >= 1 && height >= 1) sizes[view][1]({ width, height });
    });
    // oxlint-disable-next-line typescript/no-non-null-assertion -- lerretet står alltid i sin egen boks i komponenten
    observer.observe(canvas.parentElement!);
    const unzoom = listenZoom(canvas, (factor, at) => zoom(factor, localPoint(canvas, at)));
    // Finnes bare i Chromium og i sikre sammenhenger; ellers følger draingen `pointermove`.
    canvas.addEventListener("pointerrawupdate", pointers.raw);
    return () => {
      observer.disconnect();
      unzoom();
      canvas.removeEventListener("pointerrawupdate", pointers.raw);
    };
  });

  return (
    <div class={["graphics", { "med-kolonne": columned() }]}>
      {/* Nøklet på delappen: et bytte av delapp lager kolonnen på nytt. */}
      <Show when={columned() ? app() : undefined} keyed>
        {(_current) => <ToolColumn />}
      </Show>
      {/* Tegneflaten med alt som ligger oppå den, også hjelpepillen. */}
      <div class="graphics-surface">
        <canvas
          ref={canvas}
          tabindex="0"
          role="application"
          aria-label={t("a11y.canvas")}
          aria-describedby={`${view}-description`}
          style={{
            cursor: hover()?.draggable ? "move" : tool() === "move" ? "grab" : "crosshair",
          }}
          onPointerDown={pointers.down}
          onPointerMove={pointers.move}
          onPointerUp={pointers.up}
          onPointerCancel={pointers.end}
          onLostPointerCapture={pointers.end}
          onPointerLeave={() => {
            setCursor(undefined);
            setHover(undefined);
            sketch.leave();
          }}
          onKeyDown={keys}
          onContextMenu={(event) => void pointers.contextMenu(event)}
        />
        <GraphicsTexts list={list()} camera={camera()} size={size()} />
        <AxisNames view={view} list={list()} camera={camera()} size={size()} />
        <p id={`${view}-description`} class="visually-hidden">
          {summary()}
          <Show when={selectedText()}>
            {(text) => ` ${t("graphics.selected", { text: text() })}`}
          </Show>
        </p>
        <A11yNavigator
          view={view}
          viewport={visible}
          selected={selected}
          onSelect={setSelected}
          onPick={toolOn}
          onPoint={(x, y) => toolAt(x, y)}
          onMove={moveBy}
          onSummary={setSummary}
          register={(enter) => (enterList = enter)}
        />
        <ViewCorner
          view={view}
          onHome={home}
          onZoomIn={() => zoom(ZOOM_STEP)}
          onZoomOut={() => zoom(1 / ZOOM_STEP)}
        />
        <TraceControls shown={list().items.some((i) => i.type === "dots" || i.type === "ghost")} />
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
        <ToolGuide hint={tool() === "move" ? undefined : toolHint(tool())} />
      </div>
      <Show when={columned() && allToolsOpen()}>
        <AllTools />
      </Show>
    </div>
  );
}
