// ⋯-menyen i editorhodet, «Program: åpne, eksporter og del»: åpne et program fra maskinen (det
// erstatter programmet i oppgaven), lagre det som .py og kopiere resultatet som bilde. Filvelgerne
// åpnes av Rust (python_open_file, python_export_file); Arkiv-menyen kjenner ikke Python-programmet.
import { createSignal, createUniqueId, onSettled, Show } from "solid-js";
import { arrowNav } from "../focus";
import { t } from "../i18n";
import { ariaBool } from "../aria";

const Icon = (props: { d: string }) => (
  <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
    <path d={props.d} />
  </svg>
);

export default function PythonFileMenu(props: {
  /** Åpning er ikke mulig mens koden kjører. */
  canOpen: boolean;
  onOpen: () => void;
  onExport: () => void;
  /** Kopier resultatet som bilde (eller kjør først når koden er endret). */
  copy: "copy" | "runAndCopy";
  canCopy: boolean;
  onCopy: () => void;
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
  onSettled(() => {
    document.addEventListener("pointerdown", outside);
    return () => document.removeEventListener("pointerdown", outside);
  });

  const pick = (action: () => void) => () => {
    close(false);
    action();
  };

  return (
    <span class="python-menu">
      <button
        ref={button}
        type="button"
        class="ikonknapp"
        aria-label={t("python.program.label")}
        title={t("python.program.label")}
        aria-haspopup="menu"
        aria-expanded={ariaBool(open())}
        aria-controls={open() ? panelId : undefined}
        onClick={() => {
          const opening = !open();
          setOpen(opening);
          if (opening) queueMicrotask(() => panel?.querySelector<HTMLElement>("button")?.focus());
        }}
      >
        <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
          <circle cx="5" cy="12" r="1.2" />
          <circle cx="12" cy="12" r="1.2" />
          <circle cx="19" cy="12" r="1.2" />
        </svg>
      </button>
      <Show when={open()}>
        <div
          ref={panel}
          id={panelId}
          class="meny python-menu-panel"
          role="menu"
          aria-label={t("python.program")}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.preventDefault();
              e.stopPropagation();
              close(true);
            } else arrowNav(e);
          }}
        >
          <button
            type="button"
            role="menuitem"
            class="menyvalg"
            aria-disabled={ariaBool(!props.canOpen)}
            onClick={() => props.canOpen && pick(props.onOpen)()}
          >
            <Icon d="M3 7h6l2 2h10v10H3z" />
            {t("python.program.open")}
          </button>
          <button
            type="button"
            role="menuitem"
            class="menyvalg"
            onClick={() => pick(props.onExport)()}
          >
            <Icon d="M12 4v11M7 10l5 5 5-5M5 20h14" />
            {t("python.program.export")}
          </button>
          <button
            type="button"
            role="menuitem"
            class="menyvalg"
            aria-disabled={ariaBool(!props.canCopy)}
            onClick={() => props.canCopy && pick(props.onCopy)()}
          >
            <Icon d="M8 8h12v12H8zM16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2" />
            {props.copy === "copy" ? t("python.copySheet") : t("python.runAndCopy")}
          </button>
        </div>
      </Show>
    </span>
  );
}
