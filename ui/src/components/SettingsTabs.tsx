// Faner i en dialog, med piltaster mellom dem.
import { createSignal, createUniqueId, For, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import { arrowNav } from "../focus";
import { ariaBool } from "../aria";

export interface Tab {
  id: string;
  label: string;
  content: () => JSX.Element;
}

export default function SettingsTabs(props: { label: string; tabs: Tab[]; class?: string }) {
  const prefix = createUniqueId();
  // oxlint-disable-next-line solid/reactivity -- startfanen; fanelisten lages på nytt ved hver tegning, og valget skal stå
  const [current, setCurrent] = createSignal(props.tabs[0].id);
  return (
    <>
      <div
        class={["dialog-tabs", props.class]}
        role="tablist"
        aria-label={props.label}
        onKeyDown={arrowNav}
      >
        <For each={props.tabs}>
          {(tab) => (
            <button
              type="button"
              role="tab"
              id={`${prefix}-tab-${tab.id}`}
              aria-selected={ariaBool(current() === tab.id)}
              aria-controls={current() === tab.id ? `${prefix}-panel-${tab.id}` : undefined}
              onClick={() => setCurrent(tab.id)}
            >
              {tab.label}
            </button>
          )}
        </For>
      </div>
      <For each={props.tabs}>
        {(tab) => (
          <Show when={current() === tab.id}>
            <div
              class="dialog-tab"
              role="tabpanel"
              id={`${prefix}-panel-${tab.id}`}
              aria-labelledby={`${prefix}-tab-${tab.id}`}
            >
              {tab.content()}
            </div>
          </Show>
        )}
      </For>
    </>
  );
}
