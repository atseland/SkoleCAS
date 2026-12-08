import { For, onCleanup, onMount, Show } from "solid-js";
import { arrowNav } from "../focus";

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
}) {
  let menu!: HTMLDivElement;
  const before = document.activeElement;
  const close = () => {
    props.onClose();
    if (before instanceof HTMLElement && before.isConnected) before.focus();
  };
  const outside = (event: Event) => {
    if (!menu.contains(event.target as Node)) props.onClose();
  };
  onMount(() => {
    // Holder menyen inne i vinduet. Med større skrift er siden forstørret (i nettleseren), og
    // da regnes vinduet og klikkstedet om til sidens egne piksler.
    const zoom = Number(document.documentElement.style.zoom) || 1;
    const [width, height] = [window.innerWidth / zoom, window.innerHeight / zoom];
    menu.style.maxHeight = `${height - 8}px`;
    menu.style.left = `${Math.max(4, Math.min(props.x / zoom, width - menu.offsetWidth - 4))}px`;
    menu.style.top = `${Math.max(4, Math.min(props.y / zoom, height - menu.offsetHeight - 4))}px`;
    menu.querySelector("button")?.focus();
    document.addEventListener("pointerdown", outside, true);
    onCleanup(() => document.removeEventListener("pointerdown", outside, true));
  });
  const sections = () =>
    (props.sections ?? [{ items: props.items ?? [] }]).filter((s) => s.items.length > 0);
  const entry = (item: MenuItem) => (
    <button
      type="button"
      role={item.checked === undefined ? "menuitem" : "menuitemradio"}
      aria-checked={item.checked}
      class="menyvalg"
      classList={{ "to-linjer": item.detail !== undefined && item.checked !== undefined }}
      aria-disabled={item.disabled || undefined}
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
