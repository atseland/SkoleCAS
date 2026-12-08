// Hjelpepillen: hva det aktive verktøyet venter på, øverst og midt i grafikken der klikkene skjer.
import { Show } from "solid-js";
import { toolTitle } from "../customTools";
import { iconFor } from "../geometryTools";
import { t } from "../i18n";
import { setTool, tool } from "../layout";
import { shortcut } from "../shortcuts";
import { pickCount } from "../tools";
import { ToolIcon } from "./Icon";

/** Uten `hint` er det ikke noe verktøy å veilede om. */
export default function ToolGuide(props: { hint: string | undefined }) {
  const active = () => props.hint !== undefined;

  function stop(button: HTMLElement) {
    const canvas = button.closest(".graphics, .space")?.querySelector("canvas");
    setTool("move");
    // Knappen forsvinner; fokus blir i grafikkfeltet.
    canvas?.focus();
  }

  return (
    <div class="tool-guide" classList={{ idle: !active() }}>
      <div class="hjelpepille">
        <Show when={active()}>
          <span class="tool-guide-ikon">
            <ToolIcon name={iconFor(tool())} />
          </span>
        </Show>
        {/* Området finnes hele tiden, så skjermleseren leser opp verktøyet når det velges. */}
        <div role="status" aria-live="polite" class="tool-guide-tekst">
          <Show when={active()}>
            <span>
              <b>{toolTitle(tool())}:</b> {props.hint}
            </span>
          </Show>
        </div>
        <Show when={active()}>
          <Show when={pickCount() > 0}>
            <span class="tool-guide-picked">{t("toolguide.picked", { count: pickCount() })}</span>
          </Show>
          <button
            type="button"
            class="tekstknapp kant"
            aria-keyshortcuts={shortcut("cancelTool").keys}
            onClick={(e) => stop(e.currentTarget)}
          >
            {t("toolguide.cancel")} <span class="tast">{shortcut("cancelTool").shown}</span>
          </button>
        </Show>
      </div>
    </div>
  );
}
