import { createSignal, onSettled, Show } from "solid-js";
import { api } from "../api";
import { showAppNotices } from "../appdata";
import { t } from "../i18n";
import { loadView } from "../prefs";
import { fail, followTasks, refresh } from "../state";
import Dialog from "./Dialog";

/** Tilbyr sikkerhetskopien fra en økt som ikke ble avsluttet. */
export default function RecoveryDialog() {
  const [name, setName] = createSignal<string>();

  onSettled(() => {
    api
      .recoverable()
      .then((found) => setName(found ?? undefined))
      .catch(fail);
  });

  async function answer(accept: boolean) {
    setName(undefined);
    try {
      await api.recover(accept);
    } catch (reason) {
      fail(reason);
    }
    await followTasks();
    await loadView();
    await refresh();
    await showAppNotices();
  }

  return (
    <Show when={name()}>
      {(found) => (
        // Spørsmålet må besvares: før det er gjort, tas det ingen ny sikkerhetskopi.
        <Dialog title={t("recovery.title")}>
          <p>{t("recovery.text", { name: found() })}</p>
          <div class="actions">
            <button type="button" class="leading" onClick={() => void answer(false)}>
              {t("recovery.discard")}
            </button>
            <button type="button" class="primary" autofocus onClick={() => void answer(true)}>
              {t("recovery.restore")}
            </button>
          </div>
        </Dialog>
      )}
    </Show>
  );
}
