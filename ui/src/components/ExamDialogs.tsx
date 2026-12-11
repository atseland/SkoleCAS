// Bekreftelsene før eksamensmodus starter og avsluttes, og oppsummeringen etterpå.
import { createSignal, For, Show } from "solid-js";
import { dismissSummary, endExam, startExam, summary } from "../exam";
import { replacing } from "../files";
import { language, t } from "../i18n";
import { prefsApi, type ExamSummary } from "../prefsApi";
import { fail } from "../state";
import Dialog from "./Dialog";
import { Check } from "./SettingsPreferences";

export function ExamStartDialog(props: { onClose: () => void }) {
  const [blockPaste, setBlockPaste] = createSignal(true);
  function start() {
    const block = blockPaste();
    props.onClose();
    // Ulagrede endringer tas opp først.
    replacing(() => startExam(block));
  }
  return (
    <Dialog title={t("exam.startTitle")} onCancel={props.onClose}>
      <div class="wide-form">
        <p>{t("exam.startText")}</p>
        <p class="hint">{t("exam.notSecure")}</p>
        <Check label={t("exam.blockPaste")} checked={blockPaste()} onChange={setBlockPaste} />
        <div class="actions">
          <button type="button" onClick={() => props.onClose()}>
            {t("common.cancel")}
          </button>
          <button type="button" class="primary" onClick={start}>
            {t("exam.start")}
          </button>
        </div>
      </div>
    </Dialog>
  );
}

export function ExamEndDialog(props: { onClose: () => void }) {
  async function end() {
    try {
      await endExam();
    } catch (reason) {
      fail(reason);
    }
    props.onClose();
  }
  return (
    <Dialog title={t("exam.endTitle")} onCancel={props.onClose}>
      <div class="wide-form">
        <p>{t("exam.endText")}</p>
        <div class="actions">
          <button type="button" onClick={() => props.onClose()}>
            {t("exam.continue")}
          </button>
          <button type="button" class="primary" onClick={() => void end()}>
            {t("exam.end")}
          </button>
        </div>
      </div>
    </Dialog>
  );
}

const when = (ms: number) => new Date(ms).toLocaleString(language() === "en" ? "en-GB" : "nb-NO");

export const duration = (ms: number) => {
  const seconds = Math.max(0, Math.floor(ms / 1000));
  return [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60]
    .map((n) => String(n).padStart(2, "0"))
    .join(":");
};

function Summary(props: { found: ExamSummary }) {
  const [saved, setSaved] = createSignal(false);
  async function save() {
    try {
      setSaved((await prefsApi.saveExamLog()).done);
    } catch (reason) {
      fail(reason);
    }
  }
  const rows = (): [string, string | number][] => [
    [t("exam.startedAt"), when(props.found.started)],
    [t("exam.endedAt"), when(props.found.ended)],
    [t("exam.duration"), duration(props.found.ended - props.found.started)],
    [t("exam.focusLosses"), props.found.focusLosses],
    [t("exam.closeAttempts"), props.found.closeAttempts],
    [t("exam.minimizeAttempts"), props.found.minimizeAttempts],
    [t("exam.pasteStopped"), props.found.pasteBlocked],
    [t("exam.restarts"), props.found.restarts],
    [t("exam.fileDialogs"), props.found.fileDialogs],
    [t("exam.dialogTime"), duration(props.found.dialogSeconds * 1000)],
    [t("exam.dialogFocusLosses"), props.found.dialogFocusLosses],
  ];
  return (
    <Dialog title={t("exam.summaryTitle")} onCancel={dismissSummary}>
      <div class="wide-form">
        <dl class="exam-summary">
          <For each={rows()}>
            {([term, value]) => (
              <>
                <dt>{term}</dt>
                <dd>{value}</dd>
              </>
            )}
          </For>
        </dl>
        <Show when={saved()}>
          <p class="hint" role="status">
            {t("export.saved")}
          </p>
        </Show>
        <div class="actions">
          <button type="button" onClick={() => void save()}>
            {t("exam.saveLog")}
          </button>
          <button type="button" class="primary" onClick={dismissSummary}>
            {t("common.close")}
          </button>
        </div>
      </div>
    </Dialog>
  );
}

export function ExamSummaryDialog() {
  return <Show when={summary()}>{(found) => <Summary found={found()} />}</Show>;
}
