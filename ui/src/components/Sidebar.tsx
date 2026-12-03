import { For } from "solid-js";
import { arrowNav } from "../focus";
import { t } from "../i18n";
import { panels, SIDE_PANELS, togglePanel } from "../layout";
import { keyboardOpen, toggleKeyboard } from "../keyboard";
import Icon from "./Icon";

export default function Sidebar() {
  return (
    <nav class="sidebar" aria-label={t("sidebar.label")} onKeyDown={arrowNav}>
      <For each={SIDE_PANELS}>
        {(panel) => (
          <button
            type="button"
            aria-pressed={panels().includes(panel)}
            // Regnearket kommer senere.
            disabled={panel === "sheet"}
            title={panel === "sheet" ? t("panel.later") : undefined}
            onClick={() => togglePanel(panel)}
          >
            <Icon name={panel} />
            <span>{t(`panel.${panel}`)}</span>
          </button>
        )}
      </For>
      <button
        type="button"
        class="keyboard-toggle"
        data-keyboard
        aria-pressed={keyboardOpen()}
        aria-label={t("keyboard.toggle")}
        title={t("keyboard.toggle")}
        onPointerDown={(e) => e.preventDefault()}
        onMouseDown={(e) => e.preventDefault()}
        onClick={toggleKeyboard}
      >
        <Icon name="keyboard" />
      </button>
    </nav>
  );
}
