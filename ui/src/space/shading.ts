// Ren analyse av nett til 3D-tegningen: er nettet et lukket legeme, er det en kule, og hvilket
// gjennomsiktighetstrinn har hver trekant. Ingen three.js her, så det kan testes uten WebGL.

/** Lyset (fast i verden), brukt til å velge trinn i fyllet. */
const LIGHT: [number, number, number] = (() => {
  const v: [number, number, number] = [0.45, -0.35, 0.8];
  const n = Math.hypot(...v);
  return [v[0] / n, v[1] / n, v[2] / n];
})();

/** Antall trinn i fyllet. */
export const STEPS = 6;
/** Flater: 7–22 % etter hvor mye biten vender mot lyset. */
export const SURFACE_OPACITY = [0.07, 0.1, 0.13, 0.16, 0.19, 0.22];
/** Legemer: 5–16 %, mørkest på sidene som vender bort fra lyset. */
export const SOLID_OPACITY = [0.05, 0.072, 0.094, 0.116, 0.138, 0.16];

export interface Shape {
  /** Hver kant deles av nøyaktig to trekanter. */
  closed: boolean;
  sphere?: { center: [number, number, number]; radius: number };
}

/** Kvantiserer posisjoner, siden flate sider kan ha egne kopier av hjørnene. */
function canonical(positions: Float32Array): Int32Array {
  const ids = new Map<string, number>();
  const out = new Int32Array(positions.length / 3);
  for (let i = 0; i < out.length; i++) {
    const key = `${Math.round(positions[3 * i] * 1e4)},${Math.round(positions[3 * i + 1] * 1e4)},${Math.round(positions[3 * i + 2] * 1e4)}`;
    let id = ids.get(key);
    if (id === undefined) {
      id = ids.size;
      ids.set(key, id);
    }
    out[i] = id;
  }
  return out;
}

export function classify(
  positions: Float32Array,
  indices: Uint32Array | Uint16Array | number[],
): Shape {
  const count = positions.length / 3;
  if (count === 0 || indices.length === 0) return { closed: false };
  const id = canonical(positions);
  const edges = new Map<number, number>();
  const stride = count + 1;
  for (let t = 0; t + 2 < indices.length; t += 3) {
    for (let k = 0; k < 3; k++) {
      const a = id[indices[t + k]];
      const b = id[indices[t + ((k + 1) % 3)]];
      const key = Math.min(a, b) * stride + Math.max(a, b);
      edges.set(key, (edges.get(key) ?? 0) + 1);
    }
  }
  for (const uses of edges.values()) if (uses !== 2) return { closed: false };
  // Kule: alle hjørner like langt fra midten av omrisset.
  const lo = [Infinity, Infinity, Infinity];
  const hi = [-Infinity, -Infinity, -Infinity];
  for (let i = 0; i < count; i++) {
    for (let a = 0; a < 3; a++) {
      lo[a] = Math.min(lo[a], positions[3 * i + a]);
      hi[a] = Math.max(hi[a], positions[3 * i + a]);
    }
  }
  const center: [number, number, number] = [
    (lo[0] + hi[0]) / 2,
    (lo[1] + hi[1]) / 2,
    (lo[2] + hi[2]) / 2,
  ];
  const radius = (hi[0] - lo[0]) / 2;
  if (radius > 0) {
    let round = true;
    for (let i = 0; i < count && round; i++) {
      const d = Math.hypot(
        positions[3 * i] - center[0],
        positions[3 * i + 1] - center[1],
        positions[3 * i + 2] - center[2],
      );
      round = Math.abs(d - radius) <= radius * 0.02;
    }
    if (round) return { closed: true, sphere: { center, radius } };
  }
  return { closed: true };
}

/**
 * Trinn (0 til 5) for hver trekant. Flater (`solid` = false) får høyere trinn jo mer biten vender
 * mot lyset, uavhengig av side. Legemer får høyere trinn på sidene som vender bort fra lyset.
 */
export function levels(
  normals: Float32Array,
  indices: ArrayLike<number>,
  solid: boolean,
): Uint8Array {
  const out = new Uint8Array(Math.floor(indices.length / 3));
  for (let t = 0; t < out.length; t++) {
    const n = [0, 0, 0];
    for (let k = 0; k < 3; k++)
      for (let a = 0; a < 3; a++) n[a] += normals[indices[3 * t + k] * 3 + a];
    const length = Math.hypot(n[0], n[1], n[2]) || 1;
    const dot = (n[0] * LIGHT[0] + n[1] * LIGHT[1] + n[2] * LIGHT[2]) / length;
    // 0 når biten står på tvers av lyset, 1 når den vender rett mot det.
    const lit = solid ? (dot + 1) / 2 : Math.abs(dot);
    const step = Math.min(STEPS - 1, Math.floor(Math.max(0, lit) * STEPS));
    out[t] = solid ? STEPS - 1 - step : step;
  }
  return out;
}
