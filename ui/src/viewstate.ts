// Utsnittene i grafikkvisningene. De ligger utenfor panelene, så de overlever at panelene bygges
// om, og kan lagres med dokumentet.
import { createSignal, type Signal } from "solid-js";
import type { ViewId, Viewport } from "./api";
import type { Bounds } from "./prefsApi";
import { toWorld, type Camera, type Size } from "./render";

export const HOME: Camera = { cx: 0, cy: 0, scale: 60 };

// Signalene ligger som par i tabeller per visning; de leses og skrives der de brukes.
// oxlint-disable solid/reactivity
export const cameras: Record<ViewId, Signal<Camera>> = {
  graphics: createSignal<Camera>(HOME),
  graphics2: createSignal<Camera>(HOME),
};

/** Størrelsen visningen sist ble tegnet i. */
export const sizes: Record<ViewId, Signal<Size | undefined>> = {
  graphics: createSignal<Size>(),
  graphics2: createSignal<Size>(),
};
// oxlint-enable solid/reactivity

/** Lagrede utsnitt som venter på at visningen får en størrelse. */
export const [pending, setPending] = createSignal<Partial<Record<ViewId, Bounds>>>({});

export function viewportOf(cam: Camera, size: Size): Viewport {
  const [xmin, ymax] = toWorld(cam, size, [0, 0]);
  const [xmax, ymin] = toWorld(cam, size, [size.width, size.height]);
  return { xmin, xmax, ymin, ymax, widthPx: size.width, heightPx: size.height };
}

/** Kameraet som viser midten og bredden av `bounds` i en visning med størrelsen `size`. */
export function cameraFor(bounds: Bounds, size: Size): Camera {
  return {
    cx: (bounds.xmin + bounds.xmax) / 2,
    cy: (bounds.ymin + bounds.ymax) / 2,
    scale: size.width / (bounds.xmax - bounds.xmin),
  };
}

type Waiting = (size: Size) => void;
/** Visningene noen venter på størrelsen til, for å legge utsnittet etter den. */
export const [fitRequests, setFitRequests] = createSignal<Partial<Record<ViewId, Waiting>>>({});

/** Størrelsen `view` har når den er tegnet, også om panelet nettopp er hentet fram. */
export const requestFit = (view: ViewId) =>
  new Promise<Size>((done) => setFitRequests((all) => ({ ...all, [view]: done })));
