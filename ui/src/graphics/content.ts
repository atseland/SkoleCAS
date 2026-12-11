// Det motoren gir en grafikkvisning å tegne: tegnelisten for utsnittet, og gummistrikken til
// verktøyet under pekeren.
import { createEffect, createSignal } from "solid-js";
import { api, type DrawList, type GraphicsFrame, type Vec2, type ViewId } from "../api";
import { t } from "../i18n";
import { tool } from "../layout";
import type { Camera, Size } from "../render";
import { coalescing } from "../queue";
import { drawingHeld, fail, revision } from "../state";
import { viewportOf } from "../viewstate";
import { createWording } from "../wording";

const NOTHING: DrawList = { items: [] };

export function rubberBand(camera: () => Camera, size: () => Size) {
  const [preview, setPreview] = createSignal<DrawList>(NOTHING);
  let pointed = false;

  // Bare det nyeste pekerstedet spørres om.
  const ask = coalescing(async ([x, y]: Vec2) => {
    const active = tool();
    try {
      const next = await api.toolPreview(active, viewportOf(camera(), size()), x, y);
      if (active === tool() && pointed) setPreview(next);
    } catch (reason) {
      fail(reason);
    }
  });
  // Skissen gjelder ikke lenger når verktøyet eller innholdet endres.
  createEffect(
    () => {
      tool();
      revision();
    },
    () => void setPreview(NOTHING),
  );

  return {
    preview,
    follow(at: Vec2) {
      pointed = true;
      void ask(at);
    },
    /** Pekeren er borte. */
    leave() {
      pointed = false;
      ask.drop();
      setPreview(NOTHING);
    },
  };
}

/** Ny tegneliste når utsnittet eller innholdet endres. Eldre svar enn det viste forkastes. */
export function drawListOf(view: ViewId, camera: () => Camera, size: () => Size) {
  const [list, setList] = createSignal<GraphicsFrame>({ items: [], pointerDecimals: 2 });
  const [failure, setFailure] = createWording();
  let requested = 0;
  let shown = 0;
  createEffect(
    () => {
      revision();
      return { cam: camera(), s: size(), held: drawingHeld() };
    },
    ({ cam, s, held }) => {
      if (held || s.width < 1 || s.height < 1) return;
      const sequence = ++requested;
      api
        .drawList(view, viewportOf(cam, s))
        .then((next) => {
          if (sequence < shown) return;
          shown = sequence;
          setList(next);
          setFailure();
        })
        .catch((reason) => setFailure(() => t("engine.failed", { reason: String(reason) })));
    },
  );
  return { list, failure };
}
