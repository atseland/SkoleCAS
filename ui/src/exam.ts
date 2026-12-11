// Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07). Koden beholdes for et senere spor med SEB. Ikke slett, ikke slå på uten brukerens beslutning.
// Flagget er EXAM_MODE_ENABLED (generated/contract.ts, sendt videre som `boolean` fra flags.ts).
// Eksamensmodus i grensesnittet: status, meldinger om tapt fokus og sperren mot innliming
// utenfra. Selve reglene håndheves i Rust.
import { createSignal } from "solid-js";
import { EXAM_MODE_ENABLED } from "./flags";
import { t } from "./i18n";
import { prefsApi, type ExamEventKind, type ExamStatus, type ExamSummary } from "./prefsApi";
import { fail } from "./state";
import { inform } from "./toast";
import { inApp } from "./transport";

export const [exam, setExam] = createSignal<ExamStatus>({
  active: false,
  started: 0,
  now: 0,
  blockPaste: false,
  rules: { readFiles: true, storedText: true, close: true, guardPaste: false },
  focusLosses: 0,
  closeAttempts: 0,
  minimizeAttempts: 0,
  pasteBlocked: 0,
  restarts: 0,
  fileDialogs: 0,
  dialogSeconds: 0,
  dialogFocusLosses: 0,
  log: false,
  logPending: false,
});
export const examActive = () => exam().active;
/** Hva eksamensmodus tillater nå; reglene står i motoren (`exam_policy.rs`). */
export const examRules = () => exam().rules;
export const [summary, setSummary] = createSignal<ExamSummary>();

export async function refreshExam() {
  try {
    setExam(await prefsApi.examStatus());
  } catch (reason) {
    fail(reason);
  }
}

/** Start eksamen og last grensesnittet på nytt, så ingenting fra før blir liggende i minnet. */
export async function startExam(blockPaste: boolean) {
  if (!EXAM_MODE_ENABLED) return; // avskrudd, se toppen; motoren avviser også
  await prefsApi.examStart(blockPaste);
  window.location.reload();
}

export async function endExam() {
  setSummary(await prefsApi.examEnd());
  await refreshExam();
}

/** Vis oppsummeringen av den sist avsluttede eksamenen. */
export async function showLastLog() {
  try {
    setSummary((await prefsApi.examSummary()) ?? undefined);
  } catch (reason) {
    fail(reason);
  }
}

/** Ble appen lukket før loggen var lagret, vises den ved neste oppstart. */
export async function offerPendingLog() {
  if (exam().logPending) await showLastLog();
}

/** Lukk oppsummeringen. Loggen beholdes og kan hentes fram fra menyen. */
export function dismissSummary() {
  setSummary(undefined);
  prefsApi.examLogSeen().then(setExam).catch(fail);
}

const report = (kind: ExamEventKind) => {
  if (!examActive()) return;
  prefsApi.examEvent(kind).then(setExam).catch(fail);
};

const selected = (): string => {
  const field = document.activeElement;
  if (field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement) {
    return field.value.slice(field.selectionStart ?? 0, field.selectionEnd ?? 0);
  }
  return String(window.getSelection() ?? "");
};
const normal = (text: string) => text.replace(/\r\n/g, "\n").trim();

/** Teksten som sist ble kopiert inne i appen; bare den kan limes inn når sperren er på. */
let inside: string | undefined;
/** Husk tekst appen selv har lagt på utklippstavlen. */
export const copiedInside = (text: string) => void (inside = normal(text));

const guarded = () => examRules().guardPaste;

function refused() {
  inform(() => t("exam.pasteBlocked"));
  report("pasteBlocked");
}

/** Kan teksten limes inn? Når ikke, meldes og loggføres forsøket. */
export function allowPaste(text: string): boolean {
  const own = normal(text) !== "" && normal(text) === inside;
  if (!guarded() || own) return true;
  refused();
  return false;
}

/** Lytt etter fokus og innliming. Gir funksjonen som slutter å lytte. */
export function watchExam(): () => void {
  let dragging = false;
  const stop = (event: Event) => {
    event.preventDefault();
    event.stopImmediatePropagation();
  };
  // Leses etter at feltet selv har fylt utklippstavlen, slik regnearket gjør.
  const copied = (event: Event) => {
    const written = (event as ClipboardEvent).clipboardData?.getData("text/plain");
    copiedInside(written || selected());
  };
  const paste = (event: ClipboardEvent) => {
    if (!allowPaste(event.clipboardData?.getData("text/plain") ?? "")) stop(event);
  };
  const drop = (event: DragEvent) => {
    if (!guarded() || dragging) return;
    stop(event);
    refused();
  };
  const dragStart = () => (dragging = true);
  const dragEnd = () => (dragging = false);
  // I appen melder vinduet selv fra til motoren; i nettleseren gjør siden det. Fokus som flytter
  // seg mellom elementer på siden, går også forbi vinduet og skal ikke telles.
  const lost = (event: Event) => {
    if (event.target === window) report("focusLost");
  };
  const gained = (event: Event) => {
    if (event.target === window) report("focusGained");
  };
  const visibility = () => report(document.hidden ? "focusLost" : "focusGained");
  const events: [EventTarget, string, EventListener][] = [
    [document, "paste", paste as EventListener],
    [document, "drop", drop as EventListener],
    [document, "dragstart", dragStart],
    [document, "dragend", dragEnd],
    ...((inApp
      ? []
      : [
          [window, "blur", lost],
          [window, "focus", gained],
          [document, "visibilitychange", visibility],
        ]) as [EventTarget, string, EventListener][]),
  ];
  for (const [target, name, listener] of events) target.addEventListener(name, listener, true);
  const copies = ["copy", "cut"];
  for (const name of copies) window.addEventListener(name, copied);
  return () => {
    for (const [target, name, listener] of events) target.removeEventListener(name, listener, true);
    for (const name of copies) window.removeEventListener(name, copied);
  };
}
