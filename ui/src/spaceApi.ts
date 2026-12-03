// 3D-visningen: kommandoene og typene i crates/skolecas-api/src/space.rs.
import type { InputResult, ToolResult } from "./api";
import { call } from "./transport";

export type Vec3 = [number, number, number];

export interface ViewBox {
  min: Vec3;
  max: Vec3;
}

export interface Style3 {
  /** CSS-farge, eller navnet på en CSS-variabel (`--grid`). */
  color: string;
  opacity: number;
  wireframe: boolean;
  width: number;
  dashed: boolean;
  pointSize: number;
}

/** Tabellene er base64 av `f32` og `u32`, minste byte først. */
export type Item3 =
  | {
      type: "mesh";
      positions: string;
      normals: string;
      indices: string;
      edges: string;
      style: Style3;
      object: number | null;
    }
  | { type: "polyline"; points: string; style: Style3; object: number | null }
  | {
      type: "point";
      pos: Vec3;
      style: Style3;
      label: string | null;
      object: number | null;
      draggable: boolean;
    }
  | { type: "label"; pos: Vec3; text: string; style: Style3; object: number | null };

export interface Scene {
  view: ViewBox;
  items: Item3[];
}

export type Quality = "coarse" | "fine";

export interface SpaceClick {
  tool: string;
  object: number | null;
  /** Der pekerstrålen møter xy-planet. */
  ground: [number, number] | null;
  unitsPerPx: number;
}

export const spaceApi = {
  scene: (view: ViewBox, quality: Quality) => call<Scene>("scene3", { view, quality }),
  movePoint: (id: number, pos: Vec3, unitsPerPx: number, gesture: number | null) =>
    call<boolean>("space_move_point", { id, pos, unitsPerPx, gesture }),
  toolClick: (click: SpaceClick) => call<ToolResult>("space_tool_click", { click }),
  /** Bytt mellom punktet `(a, b, c)` og vektoren `Vektor(a, b, c)`. */
  vectorForm: (id: number, vector: boolean) => call<InputResult>("vector_form", { id, vector }),
};

function bytes(text: string): ArrayBuffer {
  const raw = atob(text);
  const out = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) out[i] = raw.charCodeAt(i);
  return out.buffer;
}

export const floats = (text: string) => new Float32Array(bytes(text));
export const integers = (text: string) => new Uint32Array(bytes(text));
