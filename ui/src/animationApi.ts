// --- animation export --- Speiler crates/skolecas-api/src/animate.rs.
import type { ObjectKind, ViewId, Viewport } from "./api";
import { call } from "./transport";

export interface Animatable {
  id: number;
  name: string;
  kind: ObjectKind;
  from: number;
  to: number;
  /** Verdien er en vinkel i radianer. */
  angle: boolean;
  /** Navnet på objektet som flyttes. */
  driver: string;
}

export interface AnimationRequest {
  view: ViewId;
  viewport: Viewport;
  object: number;
  from: number;
  to: number;
  frames: number;
  fps: number;
  width: number;
  height: number;
  format: "gif" | "frames";
}

export interface Progress {
  done: number;
  total: number;
}

export const animationApi = {
  objects: (viewport: Viewport) => call<Animatable[]>("anim_objects", { viewport }),
  start: (request: AnimationRequest) => call<Progress>("anim_start", { request }),
  step: () => call<Progress>("anim_step"),
  cancel: () => call<boolean>("anim_cancel"),
  save: () => call<{ done: boolean }>("anim_save"),
};
