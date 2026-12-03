import { For, Show } from "solid-js";
import { arrowNav } from "../focus";
import { t, type Key } from "../i18n";
import { app, panels, PRESETS, setTool, tool } from "../layout";
// --- custom tools ---
import { toolHint } from "../customTools";
import CustomToolsSection from "./CustomToolsSection";
import Icon from "./Icon";

export default function ToolsPanel() {
  const groups = () => PRESETS[app()].tools;
  return (
    <div class="panel-body scroll">
      <Show when={groups().length > 0} fallback={<p class="hint">{t("tools.none")}</p>}>
        <For each={groups()}>
          {(group) => (
            <section class="tool-group">
              <h3>{t(group.title)}</h3>
              <div class="tool-grid" role="toolbar" aria-label={t(group.title)} onKeyDown={arrowNav}>
                <For each={group.tools}>
                  {(id) => (
                    <button
                      type="button"
                      class="tool"
                      aria-pressed={tool() === id}
                      onClick={() => setTool(id)}
                    >
                      <Icon name={id} />
                      <span>{t(`tool.${id}` as Key)}</span>
                    </button>
                  )}
                </For>
              </div>
            </section>
          )}
        </For>
        {/* --- custom tools --- */}
        <Show when={app() === "graph" || app() === "geometry"}>
          <CustomToolsSection />
        </Show>
        <p class="hint">{t("tools.note")}</p>
        {/* --- layout-ux --- Veiledningen står i grafikkfeltet; her bare når det ikke vises. */}
        <Show when={!panels().some((p) => p.startsWith("graphics"))}>
          <p class="hint" role="status">
            {toolHint(tool())}
          </p>
        </Show>
      </Show>
    </div>
  );
}
