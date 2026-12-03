import { createSignal, onMount, Show } from "solid-js";
import { api } from "../api";
import { t } from "../i18n";
import { fail, refresh } from "../state";
import Dialog from "./Dialog";

/** Tilbyr sikkerhetskopien fra en økt som ikke ble avsluttet. */
export default function RecoveryDialog() {
  const [name, setName] = createSignal<string>();

  onMount(() => {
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
    await refresh();
  }

  return (
    <Show when={name()}>
      {(found) => (
        // Lukkes spørsmålet uten svar, beholdes kopien til neste gang.
        <Dialog title={t("recovery.title")} onCancel={() => setName(undefined)}>
          <p>{t("recovery.text", { name: found() })}</p>
          <div class="actions">
            <button type="button" onClick={() => void answer(false)}>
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
