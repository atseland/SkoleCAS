// «Juster» (docs/besvarelse.md U6, A3): eleven flytter og zoomer utsnittet til figuren for én
// deloppgave. Utsnittet lagres per oppgave og bokstav når eleven trykker «Ferdig» (P5); «Tilpass»
// gir det tilpassede tilbake, og da lagres ingenting.
import { createSignal, onCleanup, onSettled, Show } from "solid-js";
import { answerApi, FIGURE_H, FIGURE_W, outdated } from "../answers";
import { svgUrl } from "../canvas";
import type { Bounds } from "../generated/dto";
import { t } from "../i18n";
import { coalescing } from "../queue";
import { fail, taskList } from "../state";
import Dialog from "./Dialog";

/** Forhåndsvisningen er figuren forstørret, med samme sideforhold som i panelet. */
const SCALE = 3;
const W = FIGURE_W * SCALE;
const H = FIGURE_H * SCALE;
/** Ett trykk på + eller −. */
const STEP = 1.25;

function zoomed(
  b: Bounds,
  factor: number,
  x = (b.xmin + b.xmax) / 2,
  y = (b.ymin + b.ymax) / 2,
): Bounds {
  return {
    xmin: x + (b.xmin - x) * factor,
    xmax: x + (b.xmax - x) * factor,
    ymin: y + (b.ymin - y) * factor,
    ymax: y + (b.ymax - y) * factor,
  };
}

export default function AdjustFigure(props: {
  letter: string | null;
  /** `saved` er utsnittet som ble lagret (`null`: tilpasset), eller `undefined` når eleven avbrøt. */
  onClose: (saved?: Bounds | null) => void;
}) {
  const [svg, setSvg] = createSignal<string>();
  const [bounds, setBounds] = createSignal<Bounds>();
  /** Utsnittet er det tilpassede; da lagres «ingen valg». */
  const [fitted, setFitted] = createSignal(false);
  let open = true;
  onCleanup(() => void (open = false));
  // Utsnittet hører til oppgaven og bokstaven dialogen ble åpnet for. Er en annen oppgave valgt når
  // kallet kommer fram, avviser motoren det heller enn å lagre i feil oppgave.
  const task = taskList().active;
  // oxlint-disable-next-line solid/reactivity -- med vilje fast, som oppgaven over (se kommentaren)
  const letter = props.letter;

  // Bare det nyeste utsnittet tegnes når eleven drar fort.
  const draw = coalescing(async (wanted: Bounds | null, fit: boolean) => {
    try {
      const figure = await answerApi.figure(letter, W, H, wanted, fit, task);
      if (!open) return;
      setSvg(figure.svg ?? undefined);
      setBounds(figure.bounds);
      if (wanted === null) setFitted(fit || !figure.adjusted);
    } catch (reason) {
      if (open && !outdated(reason)) fail(reason);
    }
  });
  onSettled(() => void draw(null, false));

  const move = (next: Bounds) => {
    setBounds(next);
    setFitted(false);
    void draw(next, false);
  };
  const zoomBy = (factor: number) => {
    const from = bounds();
    if (from) move(zoomed(from, factor));
  };

  let drag: { x: number; y: number; from: Bounds } | undefined;
  const unitsPerPx = (b: Bounds, box: DOMRect) => ({
    x: (b.xmax - b.xmin) / box.width,
    y: (b.ymax - b.ymin) / box.height,
  });

  function pointerDown(event: PointerEvent) {
    const from = bounds();
    if (!from || event.button !== 0) return;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    drag = { x: event.clientX, y: event.clientY, from };
  }
  function pointerMove(event: PointerEvent) {
    if (!drag) return;
    const per = unitsPerPx(drag.from, (event.currentTarget as HTMLElement).getBoundingClientRect());
    const dx = (event.clientX - drag.x) * per.x;
    const dy = (event.clientY - drag.y) * per.y;
    const b = drag.from;
    move({ xmin: b.xmin - dx, xmax: b.xmax - dx, ymin: b.ymin + dy, ymax: b.ymax + dy });
  }
  const pointerUp = () => void (drag = undefined);

  function wheel(event: WheelEvent) {
    const b = bounds();
    if (!b) return;
    event.preventDefault();
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const per = unitsPerPx(b, box);
    const x = b.xmin + (event.clientX - box.left) * per.x;
    const y = b.ymax - (event.clientY - box.top) * per.y;
    move(zoomed(b, event.deltaY > 0 ? 1.1 : 1 / 1.1, x, y));
  }

  function keys(event: KeyboardEvent) {
    const b = bounds();
    if (!b) return;
    const step = { x: (b.xmax - b.xmin) / 10, y: (b.ymax - b.ymin) / 10 };
    const shift: Partial<Record<string, [number, number]>> = {
      ArrowLeft: [-step.x, 0],
      ArrowRight: [step.x, 0],
      ArrowUp: [0, step.y],
      ArrowDown: [0, -step.y],
    };
    const by = shift[event.key];
    if (by) {
      event.preventDefault();
      move({
        xmin: b.xmin + by[0],
        xmax: b.xmax + by[0],
        ymin: b.ymin + by[1],
        ymax: b.ymax + by[1],
      });
    } else if (event.key === "+" || event.key === "-") {
      event.preventDefault();
      move(zoomed(b, event.key === "+" ? 1 / STEP : STEP));
    }
  }

  async function finish() {
    try {
      // Valget leses når forhåndsvisningen er ferdig: «Tilpass» rett før gjelder også.
      await draw.idle();
      if (!open) return;
      const chosen = fitted() ? null : (bounds() ?? null);
      await answerApi.setFigure(letter, chosen, task);
      // oxlint-disable-next-line typescript/no-unnecessary-condition -- dialogen kan være lukket under `await`
      if (open) props.onClose(chosen);
    } catch (reason) {
      if (open && !outdated(reason)) fail(reason);
    }
  }

  const title = () =>
    letter ? t("answers.adjustTitle", { letter }) : t("answers.adjustTitleFirst");
  return (
    <Dialog title={title()} onCancel={() => props.onClose()} class="answer-adjust">
      <div
        class="answer-adjust-view"
        role="img"
        tabindex={0}
        aria-label={t("answers.dragHint")}
        title={t("answers.dragHint")}
        style={{ width: `${W}px`, height: `${H}px` }}
        onPointerDown={pointerDown}
        onPointerMove={pointerMove}
        onPointerUp={pointerUp}
        onPointerCancel={pointerUp}
        onWheel={wheel}
        onKeyDown={keys}
      >
        <Show when={svg()}>
          {(source) => <img src={svgUrl(source())} alt="" draggable="false" />}
        </Show>
      </div>
      <div class="actions answer-adjust-actions">
        <span class="answer-adjust-zoom">
          <button
            type="button"
            aria-label={t("answers.zoomOut")}
            title={t("answers.zoomOut")}
            onClick={() => zoomBy(STEP)}
          >
            −
          </button>
          <button
            type="button"
            aria-label={t("answers.zoomIn")}
            title={t("answers.zoomIn")}
            onClick={() => zoomBy(1 / STEP)}
          >
            +
          </button>
          <button type="button" disabled={fitted()} onClick={() => void draw(null, true)}>
            {t("answers.fit")}
          </button>
        </span>
        <button type="button" onClick={() => props.onClose()}>
          {t("common.cancel")}
        </button>
        <button type="button" class="primary" onClick={() => void finish()}>
          {t("answers.done")}
        </button>
      </div>
    </Dialog>
  );
}
