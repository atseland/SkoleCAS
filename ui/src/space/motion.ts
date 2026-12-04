// Bevegelsene til 3D-kameraet: rotasjon, zoom, panorering og rotasjonen som går av seg selv.
import { createEffect, onCleanup, type Accessor } from "solid-js";
import { reducedMotion } from "../a11y";
import type { Vec3 } from "../spaceApi";
import { clampElevation, clampHalf, screenAxes } from "./camera";
import { orbit, setOrbit } from "./orbit";
import type { SpaceRenderer } from "./renderer";

/** Radianer i sekundet når visningen roterer av seg selv. */
const SPIN_SPEED = 0.5;

export const turn = (azimuth: number, elevation: number) =>
  setOrbit((o) => ({
    ...o,
    azimuth: o.azimuth + azimuth,
    elevation: clampElevation(o.elevation + elevation),
  }));

export const zoom = (factor: number) =>
  setOrbit((o) => ({ ...o, half: clampHalf(o.half / factor) }));

/** Flytt boksen så innholdet følger `(dx, dy)` piksler på skjermen. */
export function pan(view: SpaceRenderer | undefined, dx: number, dy: number) {
  if (!view) return;
  const o = orbit();
  const units = view.unitsPerPx(o.center);
  const { right, up } = screenAxes(o);
  const center = o.center.map((c, i) => c - right[i] * dx * units + up[i] * dy * units) as Vec3;
  setOrbit({ ...o, center });
}

/** Roter jevnt rundt så lenge `spinning` er sann. */
export function autoSpin(spinning: Accessor<boolean>) {
  createEffect(() => {
    if (!spinning()) return;
    let previous: number | undefined;
    let tick = requestAnimationFrame(function step(now) {
      // Med mindre bevegelse roteres visningen i rolige hopp, ett i sekundet.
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
}
