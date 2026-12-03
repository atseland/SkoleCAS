import { For, onCleanup, onMount } from "solid-js";
import { arrowNav } from "../focus";

export interface MenuItem {
  label: string;
  run: () => void;
}

export default function ContextMenu(props: {
  x: number;
  y: number;
  label: string;
  items: MenuItem[];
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
    // Holder menyen inne i vinduet.
    menu.style.left = `${Math.max(4, Math.min(props.x, window.innerWidth - menu.offsetWidth - 4))}px`;
    menu.style.top = `${Math.max(4, Math.min(props.y, window.innerHeight - menu.offsetHeight - 4))}px`;
    menu.querySelector("button")?.focus();
    document.addEventListener("pointerdown", outside, true);
    onCleanup(() => document.removeEventListener("pointerdown", outside, true));
  });
  return (
    <div
      ref={menu}
      class="menu"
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
      <For each={props.items}>
        {(item) => (
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              close();
              item.run();
            }}
          >
            {item.label}
          </button>
        )}
      </For>
    </div>
  );
}
