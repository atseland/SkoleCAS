// Kjørestripen: faste Kjør- og Stopp-knapper og én tydelig tilstand. Knapper som ikke kan brukes, er
// aria-disabled og beholder fokus, så ingenting flytter seg eller mister fokus når tilstanden skifter.
import { t } from "../i18n";

export type Phase = "preparing" | "ready" | "running" | "waiting" | "done" | "error" | "stopped" | "failed";

/** Form for hver tilstand, så den kan leses uten farge (gråtoner, blass projektor). */
const SHAPE: Record<Phase, string> = {
  preparing: "◌",
  ready: "○",
  running: "◐",
  waiting: "▸",
  done: "✓",
  error: "!",
  stopped: "■",
  failed: "!",
};

const isMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);
export const RUN_KEYS = isMac ? "⌘↵" : "Ctrl+↵";
const STOP_KEYS = isMac ? "⌘." : "Ctrl+.";

export default function PythonRunStrip(props: {
  phase: Phase;
  /** Teksten ved siden av formen, for eksempel «Kjører · 3 s». */
  status: string;
  /** Et rolig hint under statusen, for eksempel etter 30 s kjøring. */
  hint: string | null;
  canRun: boolean;
  canStop: boolean;
  onRun: () => void;
  onStop: () => void;
  /** «Kopier som bilde», eller «Kjør og kopier» når koden er endret siden kjøringen. */
  copy: "copy" | "runAndCopy";
  canCopy: boolean;
  /** Kort bekreftelse ved knappen etter kopiering, ellers null. */
  copied: string | null;
  onCopy: () => void;
}) {
  return (
    <div class="python-strip" role="toolbar" aria-label={t("python.strip")}>
      <button
        type="button"
        class="python-run"
        aria-disabled={!props.canRun}
        aria-keyshortcuts="Control+Enter Meta+Enter Shift+Enter"
        onClick={() => props.canRun && props.onRun()}
      >
        <span aria-hidden="true" class="python-btn-icon">▶</span>
        {t("python.run")}
        <kbd aria-hidden="true">{RUN_KEYS}</kbd>
      </button>
      <button
        type="button"
        class="python-stop"
        aria-disabled={!props.canStop}
        aria-keyshortcuts="Control+Period Meta+Period"
        onClick={() => props.canStop && props.onStop()}
      >
        <span aria-hidden="true" class="python-btn-icon">■</span>
        {t("python.stop")}
        <kbd aria-hidden="true">{STOP_KEYS}</kbd>
      </button>
      <span class={`python-phase python-phase-${props.phase}`} data-phase={props.phase}>
        <span class="python-phase-shape" aria-hidden="true">
          {SHAPE[props.phase]}
        </span>
        <span class="python-phase-text">{props.status}</span>
        {props.hint && <span class="python-phase-hint">{props.hint}</span>}
      </span>
      <button
        type="button"
        class="python-copy"
        aria-disabled={!props.canCopy}
        onClick={() => props.canCopy && props.onCopy()}
      >
        {props.copied ?? (props.copy === "copy" ? t("python.copySheet") : t("python.runAndCopy"))}
      </button>
    </div>
  );
}
