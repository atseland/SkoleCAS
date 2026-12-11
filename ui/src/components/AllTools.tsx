// «Alle verktøy»: søk, grupper og en knapp per rad for å feste verktøyet i kolonnen (CAS).
// Samme vindu åpnes fra «Verktøy» i 3D-kortet, der det ikke finnes noen kolonne å feste i.
import {
  createMemo,
  createSignal,
  createUniqueId,
  For,
  onCleanup,
  onSettled,
  Show,
} from "solid-js";
import { setDialog } from "../commands";
import { CUSTOM_TOOLS_ENABLED } from "../flags";
import { loadTools, PREFIX, toolTitle, usableTools } from "../customTools";
import {
  groupsOf,
  hasColumn,
  iconFor,
  isPinned,
  recent,
  selectTool,
  setAllToolsOpen,
  togglePin,
} from "../geometryTools";
import { t } from "../i18n";
import { ToolIcon } from "./Icon";
import { ariaBool } from "../aria";

interface Group {
  title: string;
  tools: string[];
}

export default function AllTools(props: {
  /** Under hodet til 3D-kortet i stedet for ved kolonnen. */ fromHeader?: boolean;
}) {
  let dialog!: HTMLDivElement;
  let search!: HTMLInputElement;
  const titleId = createUniqueId();
  const searchId = createUniqueId();
  const [query, setQuery] = createSignal("");
  const before = document.activeElement;
  const pinnable = () => hasColumn();

  void loadTools();
  onSettled(() => search.focus());
  onCleanup(() => {
    setAllToolsOpen(false);
    // Fokus tilbake dit det var (en knapp i kolonnen eller i korthodet).
    if (before instanceof HTMLElement && before.isConnected && before !== document.body)
      before.focus();
  });

  const groups = createMemo<Group[]>(() => {
    const q = query().trim().toLocaleLowerCase();
    const own = usableTools().map((x) => PREFIX + x.name);
    const all: Group[] = [
      { title: t("tools.recent"), tools: q ? [] : recent() },
      ...groupsOf().map((g) => ({ title: t(g.title), tools: g.tools as string[] })),
      { title: t("tools.custom"), tools: hasColumn() ? own : [] },
    ];
    return all
      .map((g) => ({
        ...g,
        tools: g.tools.filter((id) => toolTitle(id).toLocaleLowerCase().includes(q)),
      }))
      .filter((g) => g.tools.length > 0);
  });

  const close = () => setAllToolsOpen(false);
  const names = () => [...dialog.querySelectorAll<HTMLElement>(".verktoyrad > .tekstknapp")];

  // Esc lukker det åpne vinduet først, også når fokus står på lerretet; ellers ville den avbrutt
  // verktøyet bak. En åpen meny tar Esc selv.
  function escape(event: KeyboardEvent) {
    if (
      event.key !== "Escape" ||
      event.isComposing ||
      document.querySelector('[role="menu"], dialog[open]')
    )
      return;
    event.preventDefault();
    event.stopPropagation();
    close();
  }
  onSettled(() => {
    window.addEventListener("keydown", escape, true);
    return () => window.removeEventListener("keydown", escape, true);
  });

  /** Pil opp og ned går mellom verktøyene (ikke festeknappene); fra søkefeltet ned til det første. */
  function arrows(event: KeyboardEvent) {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    const rows = names();
    const at = rows.indexOf(document.activeElement as HTMLElement);
    const next = at < 0 ? (step > 0 ? 0 : rows.length - 1) : at + step;
    if (next < 0) search.focus();
    else rows[Math.min(next, rows.length - 1)]?.focus();
    event.preventDefault();
  }

  return (
    <div
      ref={dialog}
      class={["dialog alle-verktoy", { "fra-hode": props.fromHeader }]}
      role="dialog"
      aria-labelledby={titleId}
    >
      <div class="dialoghode">
        <div>
          <h2 id={titleId}>{t("tools.all")}</h2>
        </div>
        <button
          type="button"
          class="ikonknapp"
          aria-label={t("common.close")}
          title={t("common.close")}
          onClick={close}
        >
          <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M6 6l12 12M18 6 6 18" />
          </svg>
        </button>
      </div>
      <div class="alle-verktoy-sok felt-gruppe">
        <label class="etikett" for={searchId}>
          {t("tools.find")}
        </label>
        <span class="soke">
          <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
            <circle cx="11" cy="11" r="6" />
            <path d="m20 20-4.2-4.2" />
          </svg>
          <input
            ref={search}
            id={searchId}
            type="search"
            class="felt tekst"
            placeholder={t("tools.findPlaceholder")}
            value={query()}
            autocomplete="off"
            spellcheck="false"
            onInput={(e) => setQuery(e.currentTarget.value)}
            onKeyDown={arrows}
          />
        </span>
      </div>
      <div class="alle-verktoy-liste scroll" onKeyDown={arrows}>
        <Show when={groups().length > 0} fallback={<p class="hint">{t("tools.noMatch")}</p>}>
          <For each={groups()}>
            {(group) => (
              <section>
                <h3 class="gruppetittel">{group.title}</h3>
                <ul>
                  <For each={group.tools}>
                    {(id) => (
                      <li class="verktoyrad">
                        <ToolIcon name={iconFor(id)} />
                        <button
                          type="button"
                          class="tekstknapp"
                          onClick={() => {
                            selectTool(id);
                            close();
                          }}
                        >
                          {toolTitle(id)}
                        </button>
                        <Show when={pinnable()}>
                          <button
                            type="button"
                            class="ikonknapp"
                            aria-pressed={ariaBool(isPinned(id))}
                            aria-label={t(isPinned(id) ? "tools.unpin" : "tools.pin", {
                              name: toolTitle(id),
                            })}
                            title={t(isPinned(id) ? "tools.pinned" : "tools.pinHere")}
                            onClick={() => togglePin(id)}
                          >
                            <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
                              <path d="M9 4h6l-1 6 3 3H7l3-3zM12 13v7" />
                            </svg>
                          </button>
                        </Show>
                      </li>
                    )}
                  </For>
                </ul>
              </section>
            )}
          </For>
        </Show>
        <Show when={CUSTOM_TOOLS_ENABLED && pinnable() && !query()}>
          <div class="alle-verktoy-egne">
            <For
              each={
                [
                  ["toolCreate", "tools.menu.create"],
                  ["toolManage", "tools.menu.manage"],
                ] as const
              }
            >
              {([dialogName, label]) => (
                <button
                  type="button"
                  class="tekstknapp kant"
                  onClick={() => {
                    close();
                    setDialog(dialogName);
                  }}
                >
                  {t(label)}
                </button>
              )}
            </For>
          </div>
        </Show>
      </div>
    </div>
  );
}
