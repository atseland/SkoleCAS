// Gester som 2D og 3D har felles på lerretet.

/** Hvor mye ett piksel med hjul zoomer. Klyp på styreflaten kommer som hjul med ctrl i noen
 * nettlesere, med små utslag. */
const WHEEL_SPEED = 0.0015;
const PINCH_SPEED = 0.01;
const LINE_PX = 16;

type At = Pick<MouseEvent, "clientX" | "clientY">;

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
