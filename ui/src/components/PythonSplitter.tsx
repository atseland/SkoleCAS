// Delelinjen mellom editor og resultat. Kan dras med mus eller finger, og flyttes med piltastene
// (Home og End til ytterpunktene). Dobbeltklikk, eller Enter, gir resultatet hele bredden, og igjen
// tilbake. Vises bare side ved side.
import { t } from "../i18n";
import { SPLIT_MAX, SPLIT_MIN } from "./pythonSettings";

const STEP = 5;
const clamp = (n: number) => Math.round(Math.min(SPLIT_MAX, Math.max(SPLIT_MIN, n)));

export default function PythonSplitter(props: {
  value: number;
  controls: string;
  /** Resultatet har hele bredden (editoren er skjult). */
  full: boolean;
  onChange: (value: number) => void;
  onToggleFull: () => void;
}) {
  let handle!: HTMLDivElement;

  function fromPointer(event: PointerEvent) {
    const area = handle.parentElement?.getBoundingClientRect();
    if (!area) return;
    props.onChange(clamp(((event.clientX - area.left) / area.width) * 100));
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault();
      props.onToggleFull();
      return;
    }
    const next: Record<string, number> = {
      ArrowLeft: props.value - STEP,
      ArrowDown: props.value - STEP,
      ArrowRight: props.value + STEP,
      ArrowUp: props.value + STEP,
      Home: SPLIT_MIN,
      End: SPLIT_MAX,
    };
    if (!(event.key in next)) return;
    event.preventDefault();
    if (props.full) props.onToggleFull();
    props.onChange(clamp(next[event.key]));
  }

  return (
    <div
      ref={handle}
      class="delelinje python-splitter"
      role="separator"
      tabindex="0"
      aria-orientation="vertical"
      aria-label={t("python.splitter")}
      aria-controls={props.controls}
      aria-valuemin={SPLIT_MIN}
      aria-valuemax={SPLIT_MAX}
      aria-valuenow={props.value}
      aria-valuetext={
        props.full
          ? t("python.splitterFull")
          : t("python.splitterValue", { code: props.value, output: 100 - props.value })
      }
      title={t("python.splitterHint")}
      onKeyDown={onKeyDown}
      onDblClick={() => props.onToggleFull()}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.preventDefault();
        handle.setPointerCapture(event.pointerId);
        handle.focus();
      }}
      onPointerMove={(event) => {
        if (handle.hasPointerCapture(event.pointerId)) {
          if (props.full) props.onToggleFull();
          fromPointer(event);
        }
      }}
    >
      <span class="grep" aria-hidden="true" />
    </div>
  );
}
