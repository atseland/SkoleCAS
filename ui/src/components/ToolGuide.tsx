// Veiledningen for det valgte verktøyet, vist i grafikkfeltet der klikkene skjer.
import { Show } from "solid-js";
import { toolTitle } from "../customTools";
import { t } from "../i18n";
import { setTool, tool } from "../layout";
import { pickCount } from "../tools";

export default function ToolGuide(props: { hint: string }) {
  function stop(button: HTMLElement) {
    const canvas = button.closest(".graphics, .space")?.querySelector("canvas");
    setTool("move");
    // Knappen forsvinner; fokus blir i grafikkfeltet.
    canvas?.focus();
  }

  return (
    <div class="tool-guide">
      <div role="status">
        <p class="tool-guide-name">{t("graphics.activeTool", { tool: toolTitle(tool()) })}</p>
        <p>{props.hint}</p>
      </div>
      <div class="tool-guide-foot">
        <Show when={pickCount() > 0}>
          <span class="tool-guide-picked">{t("toolguide.picked", { count: pickCount() })}</span>
        </Show>
        <button type="button" onClick={(e) => stop(e.currentTarget)}>
          {t("toolguide.cancel")}
        </button>
      </div>
    </div>
  );
}
