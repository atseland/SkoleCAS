// Verktøykolonnen til venstre i grafikken (CAS): de seks kjerneverktøyene (hurtigtast
// 1–6), verktøyene brukeren har festet, «Sist brukt» og «Alle verktøy». Én `toolbar` med én
// tabulatorstopp.
import { createMemo, createSignal, For, Show } from "solid-js";
import { loadTools, toolTitle } from "../customTools";
import { arrowNav } from "../focus";
import { t } from "../i18n";
import { tool } from "../layout";
import {
  allToolsOpen,
  CORE,
  coreOf,
  iconFor,
  pinned,
  recent,
  selectTool,
  setAllToolsOpen,
  variantOf,
  type CoreTool,
} from "../geometryTools";
import ContextMenu from "./ContextMenu";
import { iconPath, ToolIcon } from "./Icon";
import { ariaBool } from "../aria";

export default function ToolColumn() {
  const cores = CORE;
  void loadTools();
  const [menu, setMenu] = createSignal<{ core: CoreTool; x: number; y: number }>();
  // Den ene tabulatorstoppen: knappen fokus sist var på, ellers den som er valgt.
  // `ownedWrite`: «Alle verktøy» gir fokus tilbake hit i sin opprydding, og fokus setter denne.
  const [rover, setRover] = createSignal<string | undefined>(undefined, { ownedWrite: true });
  const active = createMemo(() => {
    const index = cores.findIndex((c) => (c.tools as string[]).includes(tool()));
    if (index >= 0) return `core:${index}`;
    const id = tool();
    if (pinned().includes(id)) return `pin:${id}`;
    return recent().includes(id) ? `recent:${id}` : "core:0";
  });
  const stop = (key: string) => ((rover() ?? active()) === key ? 0 : -1);
  const recents = () =>
    recent()
      .filter((id) => !coreOf(id) && !pinned().includes(id))
      .slice(0, 3);

  function press(index: number, event: MouseEvent) {
    const core = cores[index];
    selectTool(variantOf(core));
    if (core.tools.length < 2) return;
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    setMenu({ core, x: box.right + 8, y: box.top });
  }

  const quick = (id: string) => {
    const key = `${pinned().includes(id) ? "pin" : "recent"}:${id}`;
    return (
      <button
        type="button"
        class="stripeknapp"
        data-key={key}
        tabindex={stop(key)}
        aria-pressed={ariaBool(tool() === id)}
        title={toolTitle(id)}
        onClick={() => selectTool(id)}
      >
        <ToolIcon name={iconFor(id)} />
        <span class="navn">{toolTitle(id)}</span>
      </button>
    );
  };

  return (
    <div
      class="verktoykolonne"
      role="toolbar"
      aria-label={t("toolcolumn.label")}
      aria-orientation="vertical"
      onKeyDown={(event) => {
        // Pilene i variantmenyen er menyens egne.
        if ((event.target as HTMLElement).closest('[role="menu"]')) return;
        arrowNav(event);
      }}
      onFocusIn={(event) => {
        const key = (event.target as HTMLElement).dataset.key;
        if (key) setRover(key);
      }}
    >
      <For each={cores}>
        {(core, index) => {
          const variants = core.tools.length > 1;
          const name = () => t(core.label);
          const key = () => `core:${index()}`;
          const title = () =>
            t(variants ? "toolcolumn.tipVariants" : "toolcolumn.tip", {
              name: name(),
              key: index() + 1,
            });
          return (
            <button
              type="button"
              class="stripeknapp"
              data-key={key()}
              tabindex={stop(key())}
              aria-pressed={ariaBool((core.tools as string[]).includes(tool()))}
              aria-haspopup={variants ? "menu" : undefined}
              aria-expanded={ariaBool(variants ? menu()?.core === core : undefined)}
              aria-keyshortcuts={String(index() + 1)}
              title={title()}
              onClick={(event) => press(index(), event)}
            >
              <ToolIcon name={core.tools[0]} />
              <span class="navn">{name()}</span>
              <Show when={variants}>
                <span class="variantmerke" aria-hidden="true" />
              </Show>
            </button>
          );
        }}
      </For>
      <For each={pinned()}>{quick}</For>
      <Show when={recents().length > 0}>
        <hr />
        <span class="merkelapp" aria-hidden="true">
          {t("tools.recent")}
        </span>
        <For each={recents()}>{quick}</For>
      </Show>
      <span class="verktoykolonne-rom" />
      <button
        type="button"
        class="stripeknapp"
        data-key="all"
        tabindex={stop("all")}
        aria-haspopup="dialog"
        aria-expanded={ariaBool(allToolsOpen())}
        aria-pressed={ariaBool(allToolsOpen())}
        onClick={() => setAllToolsOpen(!allToolsOpen())}
      >
        <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z" />
        </svg>
        {t("tools.all")}
      </button>
      <Show when={menu()}>
        {(open) => (
          <ContextMenu
            x={open().x}
            y={open().y}
            label={t(open().core.label)}
            onClose={() => setMenu(undefined)}
            items={open().core.tools.map((id) => ({
              label: toolTitle(id),
              icon: iconPath(id),
              checked: tool() === id,
              run: () => selectTool(id),
            }))}
          />
        )}
      </Show>
    </div>
  );
}
