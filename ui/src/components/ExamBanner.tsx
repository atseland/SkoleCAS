// Banneret og rammen som viser at eksamensmodus er aktiv: klokke, brukt tid og hendelser.
import { createEffect, createSignal, onSettled, Show } from "solid-js";
import { dialogCommand } from "../commands";
import { exam, examActive, refreshExam } from "../exam";
import { language, t } from "../i18n";
import "../styles/exam.css";
import { duration } from "./ExamDialogs";

const POLL_MS = 1000;

function Active() {
  const [now, setNow] = createSignal(Date.now());
  onSettled(() => {
    const timer = setInterval(() => {
      setNow(Date.now());
      // Vinduet melder selv fra om fokus, så tellerne hentes jevnlig.
      void refreshExam();
    }, POLL_MS);
    return () => clearInterval(timer);
  });

  const [warning, setWarning] = createSignal(false);
  const incidents = () => exam().focusLosses + exam().closeAttempts + exam().minimizeAttempts;
  createEffect(incidents, (count, before) => {
    if (count > (before ?? count)) setWarning(true);
  });

  return (
    <>
      <div class="exam-frame" aria-hidden="true" />
      <div class="exam-banner" role="region" aria-label={t("exam.title")}>
        <strong>{t("exam.title")}</strong>
        <span>
          {t("exam.clock")}{" "}
          <time>{new Date(now()).toLocaleTimeString(language() === "en" ? "en-GB" : "nb-NO")}</time>
        </span>
        <span>
          {t("exam.elapsed")} <time class="exam-elapsed">{duration(now() - exam().started)}</time>
        </span>
        <span class="exam-focus">
          {t("exam.focusLosses")}: {exam().focusLosses}
        </span>
        <Show when={exam().closeAttempts + exam().minimizeAttempts > 0}>
          <span>
            {t("exam.attempts")}: {exam().closeAttempts + exam().minimizeAttempts}
          </span>
        </Show>
        <Show when={exam().pasteBlocked > 0}>
          <span>
            {t("exam.pasteStopped")}: {exam().pasteBlocked}
          </span>
        </Show>
        <Show when={exam().restarts > 0}>
          <span>
            {t("exam.restarts")}: {exam().restarts}
          </span>
        </Show>
        <button type="button" onClick={() => dialogCommand("examEnd")}>
          {t("exam.end")}
        </button>
      </div>
      <Show when={warning()}>
        <div class="exam-warning" role="alert">
          <span>{t("exam.warning")}</span>
          <button type="button" onClick={() => setWarning(false)}>
            {t("common.close")}
          </button>
        </div>
      </Show>
    </>
  );
}

export default function ExamBanner() {
  return (
    <Show when={examActive()}>
      <Active />
    </Show>
  );
}
