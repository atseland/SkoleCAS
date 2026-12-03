import { listen } from "@tauri-apps/api/event";
import { createSignal, onCleanup, onMount, Show } from "solid-js";
import { api } from "../api";
import { t } from "../i18n";
import { documentState, pauseAll } from "../state";
import Dialog from "./Dialog";

/** Spør om ulagrede endringer når Rust holder igjen lukkingen av vinduet. */
export default function CloseDialog() {
  const [open, setOpen] = createSignal(false);
  const [problem, setProblem] = createSignal<string>();

  onMount(() => {
    const stop = listen("close-requested", () => {
      pauseAll();
      setProblem(undefined);
      setOpen(true);
    }).catch(() => undefined);
    onCleanup(() => void stop.then((unlisten) => unlisten?.()));
  });

  const close = (save: boolean) =>
    api.closeWindow(save).catch((reason) => setProblem(t("save.failed", { reason: String(reason) })));

  return (
    <Show when={open()}>
      <Dialog title={t("close.title")} onCancel={() => setOpen(false)}>
        <p>{t("close.text", { name: documentState().name ?? t("document.untitled") })}</p>
        <Show when={problem()}>
          <p class="error" role="alert">
            {problem()}
          </p>
        </Show>
        <div class="actions">
          <button type="button" onClick={() => void close(false)}>
            {t("close.discard")}
          </button>
          <button type="button" onClick={() => setOpen(false)}>
            {t("close.cancel")}
          </button>
          <button type="button" class="primary" autofocus onClick={() => void close(true)}>
            {t("close.save")}
          </button>
        </div>
      </Dialog>
    </Show>
  );
}
