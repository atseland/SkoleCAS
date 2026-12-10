// 3D-visningen: kommandoene og typene i crates/skolecas-api/src/space.rs.
import type { InputResult, ToolResult } from "./api";
import { call } from "./transport";
import type { Item3, Quality, Scene, SpaceClick, Style3, Vec3, ViewBox } from "./generated/dto";
export type { Item3, Quality, Scene, SpaceClick, Style3, Vec3, ViewBox };

// Kommandoene her gjelder alltid rommet, også når et kall sendes etter et flatebytte (`transport.ts`).
const surface = "space";

export const spaceApi = {
  scene: (view: ViewBox, quality: Quality) => call<Scene>("scene3", { view, quality, surface }),
  movePoint: (id: number, pos: Vec3, unitsPerPx: number, gesture: number | null) =>
    call<boolean>("space_move_point", { id, pos, unitsPerPx, gesture, surface }),
  toolClick: (click: SpaceClick) => call<ToolResult>("space_tool_click", { click, surface }),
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
