// --- custom tools --- Brukerens verktøy i verktøypanelet.
import { For, onMount, Show } from "solid-js";
import { setDialog } from "../commands";
import { loadTools, PREFIX, usableTools } from "../customTools";
import { arrowNav } from "../focus";
import { t } from "../i18n";
import { setTool, tool } from "../layout";
import Icon, { iconOr } from "./Icon";

export default function CustomToolsSection() {
  onMount(() => void loadTools());
  return (
    <section class="tool-group custom-tools">
      <h3>{t("tools.custom")}</h3>
      <Show when={usableTools().length > 0}>
        <div class="tool-grid" role="toolbar" aria-label={t("tools.custom")} onKeyDown={arrowNav}>
          <For each={usableTools()}>
            {(own) => (
              <button
                type="button"
                class="tool"
                aria-pressed={tool() === PREFIX + own.name}
                title={own.help || own.signature}
                onClick={() => setTool(PREFIX + own.name)}
              >
                <Icon name={iconOr(own.icon, "tools")} />
                <span>{own.name}</span>
              </button>
            )}
          </For>
        </div>
      </Show>
      <div class="custom-tools-actions">
        <button type="button" onClick={() => setDialog("toolCreate")}>
          {t("tools.menu.create")}
        </button>
        <button type="button" onClick={() => setDialog("toolManage")}>
          {t("tools.menu.manage")}
        </button>
      </div>
    </section>
  );
}
