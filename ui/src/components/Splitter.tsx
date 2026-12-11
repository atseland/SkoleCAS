// Delelinjen mellom venstre panel og grafikken. Kan dras med mus eller finger, og flyttes med piltastene
// (Shift gir større steg, Home og End til ytterpunktene). Dobbeltklikk eller Enter gir standardbredden.
import { t } from "../i18n";
import { clampWidth, PANEL_MIN } from "../layout";

const STEP = 20;

export default function Splitter(props: {
  /** Panelets bredde nå, i piksler. */
  value: number;
  default: number;
  /** Bredden på arbeidsflaten, for å la plass til grafikken. */
  room: () => number;
  controls: string;
  onChange: (px: number | undefined) => void;
}) {
  let handle!: HTMLDivElement;
  const max = () => clampWidth(Infinity, props.room());
  const set = (px: number) => props.onChange(clampWidth(px, props.room()));

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault();
      props.onChange(undefined);
      return;
    }
    const step = event.shiftKey ? STEP * 4 : STEP;
    const next: Record<string, number> = {
      ArrowLeft: props.value - step,
      ArrowDown: props.value - step,
      ArrowRight: props.value + step,
      ArrowUp: props.value + step,
      Home: PANEL_MIN,
      End: max(),
    };
    if (!(event.key in next)) return;
    event.preventDefault();
    set(next[event.key]);
  }

  return (
    <div
      ref={handle}
      class="delelinje panel-splitter"
      style={{ "--bredde": `${props.value}px` }}
      role="separator"
      tabindex="0"
      aria-orientation="vertical"
      aria-label={t("layout.splitter")}
      aria-controls={props.controls}
      aria-valuemin={PANEL_MIN}
      aria-valuemax={max()}
      aria-valuenow={props.value}
      aria-valuetext={t("layout.splitterValue", { px: props.value })}
      title={t("layout.splitterHint")}
      onKeyDown={onKeyDown}
      onDblClick={() => props.onChange(undefined)}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.preventDefault();
        handle.setPointerCapture(event.pointerId);
        handle.focus();
      }}
      onPointerMove={(event) => {
        if (!handle.hasPointerCapture(event.pointerId)) return;
        // Arbeidsflaten har 12 px kant; linja står midt i mellomrommet etter panelet.
        const area = handle.parentElement?.getBoundingClientRect();
        if (!area) return;
        set(event.clientX - area.left - 12 - 6);
      }}
    >
      <span class="grep" aria-hidden="true" />
    </div>
  );
}
