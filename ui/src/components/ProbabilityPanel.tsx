// Sannsynlighetspanelet: fordelinger og hypotesetester. All utregning skjer i Rust.
import { createEffect, For, Match, on, Show, Switch } from "solid-js";
import { arrowNav } from "../focus";
import { t } from "../i18n";
import { load, section, setSection, settings } from "../probability";
import { revision } from "../state";
import "../styles/probability.css";
import ProbabilityDistribution from "./ProbabilityDistribution";
import ProbabilityTests from "./ProbabilityTests";

const SECTIONS = ["distributions", "tests"] as const;

export default function ProbabilityPanel() {
  // Dokumentet kan ha endret seg: angring, åpning, gjenoppretting.
  createEffect(on(revision, () => void load()));

  return (
    <div class="panel-body probability">
      <div
        class="probability-tabs"
        role="tablist"
        aria-label={t("probability.sections")}
        onKeyDown={arrowNav}
      >
        <For each={SECTIONS}>
          {(id) => (
            <button
              type="button"
              role="tab"
              id={`probability-tab-${id}`}
              aria-selected={section() === id}
              aria-controls="probability-section"
              onClick={() => setSection(id)}
            >
              {t(`probability.section.${id}`)}
            </button>
          )}
        </For>
      </div>
      <div
        id="probability-section"
        class="probability-section"
        role="tabpanel"
        aria-labelledby={`probability-tab-${section()}`}
      >
        <Show when={settings()}>
          <Switch>
            <Match when={section() === "distributions"}>
              <ProbabilityDistribution />
            </Match>
            <Match when={section() === "tests"}>
              <ProbabilityTests />
            </Match>
          </Switch>
        </Show>
      </div>
    </div>
  );
}
