// «Program»-menyen i dokumentlinjen: åpne et program fra maskinen og lagre det som .py. Filvelgerne
// åpnes av Rust (python_open_file, python_export_file); Arkiv-menyen kjenner ikke Python-filene.
import { createSignal, createUniqueId, onCleanup, onMount, Show } from "solid-js";
import { t } from "../i18n";

export default function PythonFileMenu(props: {
  /** Åpning er ikke mulig mens koden kjører. */
  canOpen: boolean;
  onOpen: () => void;
  onExport: () => void;
}) {
  const [open, setOpen] = createSignal(false);
  const panelId = createUniqueId();
  let button!: HTMLButtonElement;
  let panel: HTMLDivElement | undefined;

  const close = (refocus: boolean) => {
    setOpen(false);
    if (refocus) button.focus();
  };
  const outside = (event: PointerEvent) => {
    const target = event.target as Node;
    if (open() && !panel?.contains(target) && !button.contains(target)) close(false);
  };
  onMount(() => document.addEventListener("pointerdown", outside));
  onCleanup(() => document.removeEventListener("pointerdown", outside));

  return (
    <span class="python-view python-program">
      <button
        ref={button}
        type="button"
        aria-expanded={open()}
        aria-controls={panelId}
        onClick={() => {
          setOpen(!open());
          if (open()) queueMicrotask(() => panel?.querySelector<HTMLElement>("button")?.focus());
        }}
      >
        {t("python.program")}
        <span aria-hidden="true"> ▾</span>
      </button>
      <Show when={open()}>
        <div
          ref={panel}
          id={panelId}
          class="python-view-panel python-program-panel"
          role="group"
          aria-label={t("python.program")}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.preventDefault();
              e.stopPropagation();
              close(true);
            }
          }}
        >
          <button
            type="button"
            aria-disabled={!props.canOpen}
            onClick={() => {
              if (!props.canOpen) return;
              close(false);
              props.onOpen();
            }}
          >
            {t("python.program.open")}
          </button>
          <button
            type="button"
            onClick={() => {
              close(false);
              props.onExport();
            }}
          >
            {t("python.program.export")}
          </button>
        </div>
      </Show>
    </span>
  );
}
