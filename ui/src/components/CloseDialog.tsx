import { createSignal, onCleanup, onSettled, Show } from "solid-js";
import { api } from "../api";
import { settleEdits } from "../documentScope";
import { save, setWaiting, waiting } from "../files";
import { t } from "../i18n";
import { documentState, pauseAll, refresh } from "../state";
import { logError, onHost } from "../transport";
import Dialog from "./Dialog";

/** Spør om ulagrede endringer før vinduet lukkes eller dokumentet byttes ut. */
export default function CloseDialog() {
  const [closing, setClosing] = createSignal(false);
  const [problem, setProblem] = createSignal<string>();

  onSettled(() => {
    onCleanup(
      onHost<{ verify?: boolean } | null>("close-requested", (request) => void ask(request?.verify === true)),
    );
  });

  /** `verify`: dokumentet i motoren er lagret, men noe (f.eks. det eleven nettopp skrev i
   * Python-panelet) kan være på vei dit. Send det først; mangler ingenting da, lukkes vinduet. */
  async function ask(verify: boolean) {
    if (verify) {
      let settled = true;
      try {
        await settleEdits();
        await refresh();
      } catch (reason) {
        // Et avvist utkast: spør, og «Lagre» viser feilen.
        logError(reason);
        settled = false;
      }
      if (settled && !documentState().dirty) {
        await api.closeWindow(false).catch(logError);
        return;
      }
    }
    pauseAll();
    setProblem(undefined);
    setClosing(true);
  }

  const dismiss = () => {
    setClosing(false);
    setWaiting(undefined);
    setProblem(undefined);
  };

  /** `keep`: lagre først. Avbrytes lagringen, blir spørsmålet stående. */
  async function answer(keep: boolean) {
    if (closing()) {
      try {
        // Det eleven har skrevet (f.eks. i Python-panelet) skal med; er det avvist, lagres ingenting.
        if (keep) await settleEdits();
        if (await api.closeWindow(keep)) dismiss();
      } catch (reason) {
        setProblem(t("save.failed", { reason: String(reason) }));
      }
      return;
    }
    const action = waiting();
    if (keep && !(await save())) return;
    dismiss();
    await action?.();
  }

  return (
    <Show when={closing() || waiting()}>
      <Dialog title={t("close.title")} onCancel={dismiss}>
        <p>
          {t(closing() ? "close.text" : "replace.text", {
            name: documentState().name ?? t("document.untitled"),
          })}
        </p>
        <Show when={problem()}>
          <p class="error" role="alert">
            {problem()}
          </p>
        </Show>
        <div class="actions">
          <button type="button" class="leading" onClick={() => void answer(false)}>
            {t("close.discard")}
          </button>
          <button type="button" onClick={dismiss}>
            {t("close.cancel")}
          </button>
          <button type="button" class="primary" autofocus onClick={() => void answer(true)}>
            {t(documentState().name === null ? "close.saveAs" : "close.save")}
          </button>
        </div>
      </Dialog>
    </Show>
  );
}
