import { type JSX, onCleanup, onMount } from "solid-js";

/** Modal dialog; nettleserens `<dialog>` holder fokus inne og lukker med Escape. */
export default function Dialog(props: { title: string; onCancel: () => void; children: JSX.Element }) {
  let dialog!: HTMLDialogElement;
  const before = document.activeElement;
  onMount(() => dialog.showModal());
  onCleanup(() => {
    dialog.close();
    if (before instanceof HTMLElement && before.isConnected) before.focus();
  });
  return (
    <dialog
      ref={dialog}
      aria-labelledby="dialog-title"
      onCancel={(event) => {
        event.preventDefault();
        props.onCancel();
      }}
    >
      <h2 id="dialog-title">{props.title}</h2>
      {props.children}
    </dialog>
  );
}
