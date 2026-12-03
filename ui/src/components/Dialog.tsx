import { createUniqueId, type JSX, onCleanup, onMount } from "solid-js";
import { mainInput } from "./A11yAnnouncer";

/** Modal dialog; nettleserens `<dialog>` holder fokus inne og lukker med Escape. */
export default function Dialog(props: {
  title: string;
  /** Vises under tittelen, f.eks. formelen dialogen gjelder. */
  subtitle?: JSX.Element;
  /** Uten `onCancel` må brukeren velge en av knappene. */
  onCancel?: () => void;
  children: JSX.Element;
}) {
  let dialog!: HTMLDialogElement;
  const before = document.activeElement;
  let leaving = false;
  const titleId = createUniqueId();
  onMount(() => dialog.showModal());
  onCleanup(() => {
    leaving = true;
    dialog.close();
    // --- a11y --- Fokus tilbake dit det var; er elementet borte, til inntastingen.
    if (before instanceof HTMLElement && before.isConnected && before !== document.body) {
      before.focus();
    } else mainInput()?.focus();
  });
  return (
    <dialog
      ref={dialog}
      aria-labelledby={titleId}
      onCancel={(event) => {
        event.preventDefault();
        props.onCancel?.();
      }}
      // Noen nettlesere lukker ved gjentatt Escape selv om «cancel» stoppes.
      onClose={() => !leaving && !props.onCancel && dialog.isConnected && dialog.showModal()}
    >
      <h2 id={titleId}>{props.title}</h2>
      {/* --- layout-ux --- */}
      {props.subtitle && <div class="dialog-subtitle">{props.subtitle}</div>}
      {props.children}
    </dialog>
  );
}
