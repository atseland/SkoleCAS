// Kommandoene for animasjonseksport (crates/skolecas-api/src/animate.rs).
import type { Viewport } from "./api";
import { call } from "./transport";
import type { Animatable, AnimationRequest, Progress } from "./generated/dto";
export type { Animatable, AnimationRequest, Progress };

export const animationApi = {
  objects: (viewport: Viewport) => call<Animatable[]>("anim_objects", { viewport }),
  start: (request: AnimationRequest) => call<Progress>("anim_start", { request }),
  step: () => call<Progress>("anim_step"),
  cancel: () => call<boolean>("anim_cancel"),
  save: () => call<{ done: boolean }>("anim_save"),
};
