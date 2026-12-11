// Panorering og zoom i en grafikkvisning.
import type { Vec2 } from "../api";
import { toWorld, type Camera, type Size } from "../render";

const MIN_SCALE = 1e-9;
const MAX_SCALE = 1e9;

/**
 * `update` får en endring og bruker den på kameraet som sist ble satt. Klyp panorerer og zoomer i
 * samme tick, og zoomen skal bygge på panoreringen også før visningen er oppdatert.
 */
export function cameraMotion(update: (change: (cam: Camera) => Camera) => void, size: () => Size) {
  /** Zoom slik at punktet `at` (skjermkoordinater) blir liggende. */
  function zoom(factor: number, at: Vec2 = [size().width / 2, size().height / 2]) {
    update((cam) => {
      const scale = Math.min(MAX_SCALE, Math.max(MIN_SCALE, cam.scale * factor));
      const [wx, wy] = toWorld(cam, size(), at);
      const keep = cam.scale / scale;
      return { scale, cx: wx + (cam.cx - wx) * keep, cy: wy + (cam.cy - wy) * keep };
    });
  }

  /** Flytt innholdet `dx`, `dy` piksler. */
  function pan(dx: number, dy: number) {
    update((cam) => ({
      ...cam,
      cx: cam.cx - dx / cam.scale,
      cy: cam.cy + dy / (cam.scale * (cam.ratio ?? 1)),
    }));
  }

  return { zoom, pan };
}
