// Segmentet øverst i venstre kort: Fordelinger eller Hypotesetest. Hver del tegner sine egne kort,
// så segmentet står i begge og tar fokuset med seg når delen byttes.
import { For } from "solid-js";
import { arrowNav } from "../focus";
import { t } from "../i18n";
import { section, setSection } from "../probability";
import { ariaBool } from "../aria";

const SECTIONS = ["distributions", "tests"] as const;

export default function ProbabilitySwitch() {
  return (
    <div class="panelhode probability-switch">
      <div
        class="segment"
        role="group"
        aria-label={t("probability.sections")}
        onKeyDown={arrowNav}
      >
        <For each={SECTIONS}>
          {(id) => (
            <button
              type="button"
              aria-pressed={ariaBool(section() === id)}
              onClick={() => {
                setSection(id);
                // Delen byttes ut, og med den knappen som hadde fokus.
                queueMicrotask(() =>
                  document
                    .querySelector<HTMLElement>('.probability-switch [aria-pressed="true"]')
                    ?.focus(),
                );
              }}
            >
              {t(`probability.section.${id}`)}
            </button>
          )}
        </For>
      </div>
    </div>
  );
}
