import { createEffect, For, onSettled, Show } from "solid-js";
import { arrowNav } from "../focus";
import { ariaBool } from "../aria";
import { itemAt } from "../arrays";

export interface MenuItem {
  label: string;
  run: () => void;
  /** Hurtigtasten slik den vises, og slik `aria-keyshortcuts` vil ha den. */
  shortcut?: { shown: string; keys: string };
  /** Mindre tekst under navnet, f.eks. mappen til en fil. */
  detail?: string;
  /** Teksten som vises, når den er kortere enn navnet knappen leses opp som. */
  short?: string;
  /** Banen til et strekikon på et 24×24-rutenett, foran navnet. */
  icon?: string;
  /** Valget er ikke tilgjengelig ennå: vises dempet, og gjør ingenting. */
  disabled?: boolean;
  /** Et valg i en gruppe der ett er valgt: vises med hake og leses som radioknapp. */
  checked?: boolean;
}

/** Valg som hører sammen; gruppene skilles med en strek. */
export interface MenuSection {
  heading?: string;
  items: MenuItem[];
}

export default function ContextMenu(props: {
  x: number;
  y: number;
  label: string;
  /** Enten en flat liste, eller grupper med skillelinjer. */
  items?: MenuItem[];
  sections?: MenuSection[];
  onClose: () => void;
  /** Hvor fokus går når menyen lukkes; ellers dit fokus var da den ble åpnet. */
  returnFocus?: HTMLElement;
}) {
  let menu!: HTMLDivElement;
  // oxlint-disable-next-line solid/reactivity -- med vilje: der fokus skulle tilbake da menyen åpnet
  const before = props.returnFocus ?? document.activeElement;
  const close = () => {
    props.onClose();
    if (before instanceof HTMLElement && before.isConnected) before.focus();
  };
  const outside = (event: Event) => {
    if (!menu.contains(event.target as Node)) props.onClose();
  };
  /** Holder menyen inne i vinduet, også når valgene kommer etter at den er åpnet. */
  function place() {
    // Med større skrift er siden forstørret (i nettleseren), og da regnes vinduet og klikkstedet
    // om til sidens egne piksler.
    const zoom = Number(document.documentElement.style.zoom) || 1;
    const [width, height] = [window.innerWidth / zoom, window.innerHeight / zoom];
    menu.style.maxHeight = `${height - 8}px`;
    menu.style.left = `${Math.max(4, Math.min(props.x / zoom, width - menu.offsetWidth - 4))}px`;
    menu.style.top = `${Math.max(4, Math.min(props.y / zoom, height - menu.offsetHeight - 4))}px`;
  }
  const buttons = () => [...menu.querySelectorAll<HTMLButtonElement>("button")];
  // Valget som hadde fokus, så fokus kan settes tilbake når valgene tegnes på nytt (forslagene til
  // en funksjon kommer etter at menyen er åpnet, foran valgene som står der). Valget kjennes på
  // navnet, ikke plassen; plassen brukes bare når valget er borte.
  let focusedAt = 0;
  let focusedItem: string | undefined;
  // Esc lukker menyen også når fokus er falt ut av den, til `body`.
  const escape = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    if (document.activeElement && document.activeElement !== document.body) return;
    event.preventDefault();
    close();
  };
  onSettled(() => {
    place();
    buttons()[0]?.focus();
    document.addEventListener("pointerdown", outside, true);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("pointerdown", outside, true);
      document.removeEventListener("keydown", escape);
    };
  });
  const sections = () =>
    (props.sections ?? [{ items: props.items ?? [] }]).filter((s) => s.items.length > 0);
  createEffect(
    sections,
    () => {
      place();
      if (menu.contains(document.activeElement)) return;
      if (document.activeElement && document.activeElement !== document.body) return;
      const all = buttons();
      const same = all.find((button) => button.dataset.item === focusedItem);
      (same ?? itemAt(all, Math.min(focusedAt, all.length - 1)))?.focus();
    },
    { defer: true },
  );
  const entry = (item: MenuItem) => (
    <button
      type="button"
      role={item.checked === undefined ? "menuitem" : "menuitemradio"}
      aria-checked={ariaBool(item.checked)}
      data-item={item.label}
      class={["menyvalg", { "to-linjer": item.detail !== undefined && item.checked !== undefined }]}
      aria-disabled={ariaBool(item.disabled || undefined)}
      aria-label={item.short ? item.label : undefined}
      aria-description={item.detail}
      aria-keyshortcuts={item.shortcut?.keys}
      title={item.detail}
      onClick={() => {
        if (item.disabled) return;
        close();
        item.run();
      }}
    >
      <Show when={item.checked !== undefined}>
        <span class="hake" aria-hidden="true">
          {item.checked ? "✓" : ""}
        </span>
      </Show>
      <Show when={item.icon}>
        {(d) => (
          <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
            <path d={d()} />
          </svg>
        )}
      </Show>
      <span class="menu-label">
        {item.short ?? item.label}
        <Show when={item.detail}>
          <span class="menu-detail" aria-hidden="true">
            {item.detail}
          </span>
        </Show>
      </span>
      <Show when={item.shortcut}>
        {(shortcut) => (
          <kbd class="menu-shortcut snarvei" aria-hidden="true">
            {shortcut().shown}
          </kbd>
        )}
      </Show>
    </button>
  );
  return (
    <div
      ref={menu}
      class="menu meny"
      role="menu"
      aria-label={props.label}
      onFocusIn={(event) => {
        const at = buttons().indexOf(event.target as HTMLButtonElement);
        if (at < 0) return;
        focusedAt = at;
        focusedItem = (event.target as HTMLButtonElement).dataset.item;
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape" || event.key === "Tab") {
          event.preventDefault();
          event.stopPropagation();
          close();
        } else arrowNav(event);
      }}
    >
      <For each={sections()}>
        {(section, index) => (
          <>
            <Show when={index() > 0}>
              <div class="menu-separator" role="separator" />
            </Show>
            <Show when={section.heading} fallback={<For each={section.items}>{entry}</For>}>
              {(heading) => (
                <div class="menu-group" role="group" aria-label={heading()}>
                  <span class="menu-heading" aria-hidden="true">
                    {heading()}
                  </span>
                  <For each={section.items}>{entry}</For>
                </div>
              )}
            </Show>
          </>
        )}
      </For>
    </div>
  );
}
