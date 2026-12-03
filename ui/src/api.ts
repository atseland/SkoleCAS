// Speiler DTO-ene i crates/skolecas-api/src/dto.rs og kommandoene i src-tauri/src/lib.rs.
import { invoke } from "@tauri-apps/api/core";

export interface Viewport {
  xmin: number;
  xmax: number;
  ymin: number;
  ymax: number;
  widthPx: number;
  heightPx: number;
}

export interface Style {
  color: string;
  width: number;
  dash: number[] | null;
  fillOpacity: number;
  /** Diameter for punkter, skriftstørrelse for tekst. */
  pointSize: number;
}

export type Vec2 = [number, number];

export type DrawItem =
  | { type: "polyline"; points: Vec2[]; style: Style }
  | { type: "point"; pos: Vec2; style: Style; label: string | null }
  | { type: "text"; pos: Vec2; text: string; style: Style }
  | { type: "polygon"; points: Vec2[]; style: Style }
  | { type: "circle"; center: Vec2; radius: number; style: Style };

export interface DrawList {
  items: DrawItem[];
}

export interface ObjectDto {
  id: number;
  name: string | null;
  text: string;
  latex: string;
}

export type InputResult =
  | { status: "ok"; object: ObjectDto }
  /** `start` og `end` er posisjoner i strengen (UTF-16). */
  | { status: "error"; message: string; start: number; end: number };

export type ViewId = "graphics" | "graphics2";

export const api = {
  evalInput: (text: string) => invoke<InputResult>("eval_input", { text }),
  objects: () => invoke<ObjectDto[]>("objects"),
  drawList: (view: ViewId, viewport: Viewport) => invoke<DrawList>("draw_list", { view, viewport }),
};
