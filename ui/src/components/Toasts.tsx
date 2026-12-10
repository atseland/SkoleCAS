// Meldingene: feil som blir stående til de lukkes, og beskjeder som forsvinner av seg selv.
import { createEffect, createSignal, For, on, onCleanup, Show } from "solid-js";
import { t } from "../i18n";
import { dismissNotice, duration, notices, setToast, toast } from "../toast";
import Icon from "./Icon";

function Close(props: { onClose: () => void }) {
  return (
    <button type="button" class="ikonknapp" aria-label={t("common.close")} onClick={props.onClose}>
      <Icon name="close" />
    </button>
  );
}

export default function Toasts() {
  // Beskjeden blir stående så lenge pekeren eller fokus er på den.
  const [held, setHeld] = createSignal(false);
  createEffect(
    on([toast, held], ([shown, held]) => {
      const ms = shown && !held ? duration(shown) : undefined;
      if (ms === undefined) return;
      // Tidtakeren meldes ikke til `track`: grensesnittet er ledig mens beskjeden står.
      const timer = setTimeout(() => setToast(undefined), ms);
      onCleanup(() => clearTimeout(timer));
    }),
  );
  const close = () => {
    setHeld(false);
    setToast(undefined);
  };
  // Et tilbud som ikke lenger gjelder, trekkes.
  createEffect(() => {
    if (toast()?.valid?.() === false) close();
  });

  return (
    <div class="toasts">
      <For each={notices()}>
        {(text) => (
          <div class="toast error-toast" role="alert">
            <span>{text()}</span>
            <Close onClose={() => dismissNotice(text)} />
          </div>
        )}
      </For>
      {/* Området finnes hele tiden, så skjermleseren får med seg det nye innholdet. */}
      <div role="status">
        <Show when={toast()}>
          {(shown) => (
            <div
              class="toast"
              classList={{ "error-toast": shown().kind === "error" }}
              onPointerEnter={() => setHeld(true)}
              onPointerLeave={() => setHeld(false)}
              onFocusIn={() => setHeld(true)}
              onFocusOut={() => setHeld(false)}
            >
              <span>{shown().text()}</span>
              <Show when={shown().action}>
                {(offer) => (
                  <button
                    type="button"
                    class="tekstknapp kant toast-action"
                    onClick={() => {
                      const { run } = offer();
                      close();
                      run();
                    }}
                  >
                    {offer().label()}
                  </button>
                )}
              </Show>
              <Close onClose={close} />
            </div>
          )}
        </Show>
      </div>
    </div>
  );
}
