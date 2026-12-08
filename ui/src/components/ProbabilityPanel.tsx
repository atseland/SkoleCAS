// Sannsynlighetspanelet: fordelinger og hypotesetester. All utregning skjer i Rust. Hver del tegner
// to kort ved siden av hverandre: valg til venstre, diagram eller resultat til høyre.
import { createEffect, Match, on, Show, Switch } from "solid-js";
import { load, section, settings } from "../probability";
import { revision } from "../state";
import "../styles/probability.css";
import ProbabilityDistribution from "./ProbabilityDistribution";
import ProbabilityTests from "./ProbabilityTests";

export default function ProbabilityPanel() {
  // Dokumentet kan ha endret seg: angring, åpning, gjenoppretting.
  createEffect(on(revision, () => void load()));

  return (
    <div class="probability">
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
  );
}
