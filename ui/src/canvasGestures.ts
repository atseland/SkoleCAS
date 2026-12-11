// Gester som 2D og 3D har felles på lerretet.
import type { Vec2 } from "./api";

/** Hvor mye ett piksel med hjul zoomer. Klyp på styreflaten kommer som hjul med ctrl i noen
 * nettlesere, med små utslag. */
const WHEEL_SPEED = 0.0015;
const PINCH_SPEED = 0.01;
const LINE_PX = 16;

type At = Pick<MouseEvent, "clientX" | "clientY">;

/** Hendelsens sted i `element`, i piksler. */
export function localPoint(element: Element, event: At): Vec2 {
  const box = element.getBoundingClientRect();
  return [event.clientX - box.left, event.clientY - box.top];
}

/** Lenger enn dette fra der pekeren ble satt ned, er det ikke lenger et klikk. */
const CLICK_SLOP = 5;

export const beyondClick = (start: Vec2, at: Vec2) =>
  Math.hypot(at[0] - start[0], at[1] - start[1]) > CLICK_SLOP;

/**
 * Pekeren `id` flytter seg til `at` mens to pekere er nede (`pointers` har stedene fra før):
 * visningen følger midtpunktet og skaleres med avstanden mellom dem.
 */
export function pinch(
  pointers: ReadonlyMap<number, Vec2>,
  id: number,
  at: Vec2,
  view: { pan: (dx: number, dy: number) => void; zoom: (factor: number, middle: Vec2) => void },
) {
  const previous = pointers.get(id);
  const other = [...pointers].find(([one]) => one !== id)?.[1];
  if (!previous || !other) return;
  const before = Math.hypot(previous[0] - other[0], previous[1] - other[1]);
  const after = Math.hypot(at[0] - other[0], at[1] - other[1]);
  view.pan((at[0] - previous[0]) / 2, (at[1] - previous[1]) / 2);
  if (before > 0 && after > 0)
    view.zoom(after / before, [(at[0] + other[0]) / 2, (at[1] + other[1]) / 2]);
}

/**
 * Zoom med hjul og klyp på `canvas`: `zoom` får faktoren og stedet. Returverdien tar lytterne bort.
 */
export function listenZoom(canvas: HTMLElement, zoom: (factor: number, at: At) => void) {
  const wheel = (event: WheelEvent) => {
    event.preventDefault();
    const lines = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? LINE_PX : 1;
    const speed = event.ctrlKey ? PINCH_SPEED : WHEEL_SPEED;
    zoom(Math.exp(-event.deltaY * lines * speed), event);
  };
  // WebKit melder klyp på styreflaten som egne hendelser.
  let pinch = 1;
  const gesture = (event: Event) => {
    event.preventDefault();
    const e = event as Event & At & { scale: number };
    if (event.type === "gesturechange") zoom(e.scale / pinch, e);
    pinch = event.type === "gesturestart" ? 1 : e.scale;
  };
  // Må være aktiv (ikke passiv) for at preventDefault skal virke.
  canvas.addEventListener("wheel", wheel, { passive: false });
  canvas.addEventListener("gesturestart", gesture);
  canvas.addEventListener("gesturechange", gesture);
  return () => {
    canvas.removeEventListener("wheel", wheel);
    canvas.removeEventListener("gesturestart", gesture);
    canvas.removeEventListener("gesturechange", gesture);
  };
}
