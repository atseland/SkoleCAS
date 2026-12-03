import { createEffect, createSignal, onCleanup, onMount, Show } from "solid-js";
import { api, type DrawList, type Vec2, type ViewId } from "../api";
import { render, toWorld, type Camera, type Size } from "../render";

const START: Camera = { cx: 0, cy: 0, scale: 60 };
const MIN_SCALE = 1e-9;
const MAX_SCALE = 1e9;

export default function GraphicsView(props: { view: ViewId; revision: number }) {
  let canvas!: HTMLCanvasElement;
  const [camera, setCamera] = createSignal<Camera>(START);
  const [size, setSize] = createSignal<Size>({ width: 0, height: 0 });
  const [list, setList] = createSignal<DrawList>({ items: [] });
  const [failure, setFailure] = createSignal<string>();
  let requested = 0;
  let drag: { pointer: number; x: number; y: number } | undefined;

  // Ny tegneliste når utsnittet eller innholdet endres. Svar som kommer for sent forkastes.
  createEffect(() => {
    const cam = camera();
    const s = size();
    void props.revision;
    if (s.width < 1 || s.height < 1) return;
    const [xmin, ymax] = toWorld(cam, s, [0, 0]);
    const [xmax, ymin] = toWorld(cam, s, [s.width, s.height]);
    const sequence = ++requested;
    api
      .drawList(props.view, { xmin, xmax, ymin, ymax, widthPx: s.width, heightPx: s.height })
      .then((next) => {
        if (sequence !== requested) return;
        setList(next);
        setFailure(undefined);
      })
      .catch((reason) => {
        if (sequence === requested) setFailure(`Kunne ikke hente tegningen: ${reason}`);
      });
  });

  // Tegner straks med gjeldende kamera, også mens neste tegneliste er underveis.
  createEffect(() => {
    const s = size();
    const cam = camera();
    const current = list();
    const ratio = window.devicePixelRatio || 1;
    const width = Math.round(s.width * ratio);
    const height = Math.round(s.height * ratio);
    if (canvas.width !== width) canvas.width = width;
    if (canvas.height !== height) canvas.height = height;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    render(ctx, current, cam, s);
  });

  const position = (event: MouseEvent): Vec2 => {
    const box = canvas.getBoundingClientRect();
    return [event.clientX - box.left, event.clientY - box.top];
  };

  /** Zoom slik at punktet under pekeren blir liggende. */
  function zoom(event: WheelEvent) {
    event.preventDefault();
    const at = position(event);
    const lines = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : 1;
    setCamera((cam) => {
      const wanted = cam.scale * Math.exp(-event.deltaY * lines * 0.0015);
      const scale = Math.min(MAX_SCALE, Math.max(MIN_SCALE, wanted));
      const [wx, wy] = toWorld(cam, size(), at);
      const keep = cam.scale / scale;
      return { scale, cx: wx + (cam.cx - wx) * keep, cy: wy + (cam.cy - wy) * keep };
    });
  }

  function startDrag(event: PointerEvent) {
    if (event.button !== 0) return;
    canvas.setPointerCapture(event.pointerId);
    drag = { pointer: event.pointerId, x: event.clientX, y: event.clientY };
  }

  function moveDrag(event: PointerEvent) {
    if (drag?.pointer !== event.pointerId) return;
    const dx = event.clientX - drag.x;
    const dy = event.clientY - drag.y;
    drag = { ...drag, x: event.clientX, y: event.clientY };
    setCamera((cam) => ({ ...cam, cx: cam.cx - dx / cam.scale, cy: cam.cy + dy / cam.scale }));
  }

  const endDrag = () => (drag = undefined);

  onMount(() => {
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      setSize({ width, height });
    });
    observer.observe(canvas.parentElement!);
    // Må være aktiv (ikke passiv) for at preventDefault skal virke.
    canvas.addEventListener("wheel", zoom, { passive: false });
    onCleanup(() => {
      observer.disconnect();
      canvas.removeEventListener("wheel", zoom);
    });
  });

  return (
    <section class="panel graphics" aria-label="Grafikk">
      <canvas
        ref={canvas}
        onPointerDown={startDrag}
        onPointerMove={moveDrag}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
        onLostPointerCapture={endDrag}
      />
      <button class="reset" type="button" onClick={() => setCamera(START)}>
        Nullstill utsnitt
      </button>
      <Show when={failure()}>
        <p class="error overlay" role="alert">
          {failure()}
        </p>
      </Show>
    </section>
  );
}
