// Skillelinjen mellom kode og resultat. Kan dras med mus eller finger, og flyttes med piltastene
// (Home og End til ytterpunktene, Enter tilbake til midten). Vises bare side ved side.
import { t } from "../i18n";
import { SPLIT_MAX, SPLIT_MIN } from "./pythonSettings";

const STEP = 5;
const clamp = (n: number) => Math.round(Math.min(SPLIT_MAX, Math.max(SPLIT_MIN, n)));

export default function PythonSplitter(props: { value: number; controls: string; onChange: (value: number) => void }) {
  let handle!: HTMLDivElement;

  function fromPointer(event: PointerEvent) {
    const area = handle.parentElement!.getBoundingClientRect();
    props.onChange(clamp(((event.clientX - area.left) / area.width) * 100));
  }

  function onKeyDown(event: KeyboardEvent) {
    const next: Record<string, number> = {
      ArrowLeft: props.value - STEP,
      ArrowDown: props.value - STEP,
      ArrowRight: props.value + STEP,
      ArrowUp: props.value + STEP,
      Home: SPLIT_MIN,
      End: SPLIT_MAX,
      Enter: 50,
    };
    if (!(event.key in next)) return;
    event.preventDefault();
    props.onChange(clamp(next[event.key]));
  }

  return (
    <div
      ref={handle}
      class="python-splitter"
      role="separator"
      tabindex="0"
      aria-orientation="vertical"
      aria-label={t("python.splitter")}
      aria-controls={props.controls}
      aria-valuemin={SPLIT_MIN}
      aria-valuemax={SPLIT_MAX}
      aria-valuenow={props.value}
      aria-valuetext={t("python.splitterValue", { code: props.value, output: 100 - props.value })}
      onKeyDown={onKeyDown}
      onDblClick={() => props.onChange(50)}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.preventDefault();
        handle.setPointerCapture(event.pointerId);
        handle.focus();
      }}
      onPointerMove={(event) => {
        if (handle.hasPointerCapture(event.pointerId)) fromPointer(event);
      }}
    />
  );
}
