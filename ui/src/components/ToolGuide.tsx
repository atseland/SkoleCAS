// Veiledningen for det valgte verktøyet, vist i grafikkfeltet der klikkene skjer.
import { Show } from "solid-js";
import { toolTitle } from "../customTools";
import { t } from "../i18n";
import { setTool, tool } from "../layout";
import { pickCount } from "../tools";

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
      {/* Området finnes hele tiden, så skjermleseren leser opp verktøyet når det velges. */}
      <div role="status">
        <Show when={active()}>
          <p class="tool-guide-name">{t("graphics.activeTool", { tool: toolTitle(tool()) })}</p>
          <p>{props.hint}</p>
        </Show>
      </div>
      <Show when={active()}>
        <div class="tool-guide-foot">
          <Show when={pickCount() > 0}>
            <span class="tool-guide-picked">{t("toolguide.picked", { count: pickCount() })}</span>
          </Show>
          <button type="button" onClick={(e) => stop(e.currentTarget)}>
            {t("toolguide.cancel")}
          </button>
        </div>
      </Show>
    </div>
  );
}
