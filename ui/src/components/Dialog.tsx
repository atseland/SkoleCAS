import { createUniqueId, onCleanup, onSettled, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import { t } from "../i18n";
import { mainInput } from "./A11yAnnouncer";

/** Modal dialog; nettleserens `<dialog>` holder fokus inne og lukker med Escape. Utseendet følger
 * designsystemets Dialog: tittel øverst til venstre, felt med etikett over, knapper nederst til høyre. */
export default function Dialog(props: {
  title: string;
  /** Vises under tittelen, f.eks. formelen dialogen gjelder. */
  subtitle?: JSX.Element;
  /** Uten `onCancel` må brukeren velge en av knappene. */
  onCancel?: () => void;
  /** Viser en lukkeknapp ved tittelen (store dialoger; de små har bare knappene nederst). */
  closeLabel?: string;
  /** `ramme`: Innstillinger og Kommandohjelp, der innholdet har egne felt uten dialogens polstring. */
  size?: "ramme";
  /** Ekstra klasse på dialogen, f.eks. for en fast bredde. */
  class?: string;
  children: JSX.Element;
}) {
  let dialog!: HTMLDialogElement;
  const before = document.activeElement;
  let leaving = false;
  const titleId = createUniqueId();
  onSettled(() => dialog.showModal());
  onCleanup(() => {
    leaving = true;
    dialog.close();
    // Fokus tilbake dit det var; er elementet borte, til inntastingen.
    if (before instanceof HTMLElement && before.isConnected && before !== document.body) {
      before.focus();
    } else mainInput()?.focus();
  });
  return (
    <dialog
      ref={dialog}
      class={`dialog ${props.size ? `dialog-${props.size}` : ""} ${props.class ?? ""}`}
      aria-labelledby={titleId}
      onCancel={(event) => {
        event.preventDefault();
        props.onCancel?.();
      }}
      // Noen nettlesere lukker ved gjentatt Escape selv om «cancel» stoppes.
      onClose={() => !leaving && !props.onCancel && dialog.isConnected && dialog.showModal()}
    >
      <div class="dialoghode">
        <div>
          <h2 id={titleId}>{props.title}</h2>
          {props.subtitle && <div class="dialog-subtitle">{props.subtitle}</div>}
        </div>
        <Show when={props.closeLabel && props.onCancel}>
          <button
            type="button"
            class="ikonknapp"
            aria-label={props.closeLabel}
            title={t("common.close")}
            onClick={() => props.onCancel?.()}
          >
            <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M6 6l12 12M18 6 6 18" />
            </svg>
          </button>
        </Show>
      </div>
      {props.children}
    </dialog>
  );
}
