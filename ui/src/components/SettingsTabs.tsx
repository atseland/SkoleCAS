// Faner i en dialog, med piltaster mellom dem.
import { createSignal, For, type JSX, Show } from "solid-js";
import { arrowNav } from "../focus";

export interface Tab {
  id: string;
  label: string;
  content: () => JSX.Element;
}

export default function SettingsTabs(props: { label: string; tabs: Tab[] }) {
  const [current, setCurrent] = createSignal(props.tabs[0].id);
  return (
    <>
      <div class="dialog-tabs" role="tablist" aria-label={props.label} onKeyDown={arrowNav}>
        <For each={props.tabs}>
          {(tab) => (
            <button
              type="button"
              role="tab"
              id={`tab-${tab.id}`}
              aria-selected={current() === tab.id}
              aria-controls={`panel-${tab.id}`}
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
            <div class="dialog-tab" role="tabpanel" id={`panel-${tab.id}`} aria-labelledby={`tab-${tab.id}`}>
              {tab.content()}
            </div>
          </Show>
        )}
      </For>
    </>
  );
}
