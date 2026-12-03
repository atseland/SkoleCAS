import { type JSX, onCleanup, onMount } from "solid-js";

/** Modal dialog; nettleserens `<dialog>` holder fokus inne og lukker med Escape. */
export default function Dialog(props: {
  title: string;
  /** Uten `onCancel` må brukeren velge en av knappene. */
  onCancel?: () => void;
  children: JSX.Element;
}) {
  let dialog!: HTMLDialogElement;
  const before = document.activeElement;
  let leaving = false;
  onMount(() => dialog.showModal());
  onCleanup(() => {
    leaving = true;
    dialog.close();
    if (before instanceof HTMLElement && before.isConnected) before.focus();
  });
  return (
    <dialog
      ref={dialog}
      aria-labelledby="dialog-title"
      onCancel={(event) => {
        event.preventDefault();
        props.onCancel?.();
      }}
      // Noen nettlesere lukker ved gjentatt Escape selv om «cancel» stoppes.
      onClose={() => !leaving && !props.onCancel && dialog.isConnected && dialog.showModal()}
    >
      <h2 id="dialog-title">{props.title}</h2>
      {props.children}
    </dialog>
  );
}
