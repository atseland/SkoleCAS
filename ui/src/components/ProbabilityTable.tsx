// Verditabellen til en diskret fordeling, med intervallet uthevet.
import { For, Show } from "solid-js";
import { t } from "../i18n";
import type { Chart } from "../probability";

export default function ProbabilityTable(props: { chart: Chart | undefined }) {
  return (
    <div
      class="probability-table scroll"
      tabindex="0"
      role="region"
      aria-label={t("probability.view.table")}
    >
      <table>
        <caption class="visually-hidden">{t("probability.tableCaption")}</caption>
        <thead>
          <tr>
            <th scope="col">x</th>
            <th scope="col">P(X = x)</th>
            <th scope="col">P(X ≤ x)</th>
          </tr>
        </thead>
        <tbody>
          <For each={props.chart?.bars}>
            {(bar) => (
              <tr classList={{ selected: bar.selected }} data-x={bar.x}>
                <th scope="row">
                  {bar.x}
                  <Show when={bar.selected}>
                    <span class="visually-hidden"> ({t("probability.inInterval")})</span>
                  </Show>
                </th>
                <td>{bar.pText}</td>
                <td>{bar.cText}</td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
      <Show when={(props.chart?.stride ?? 1) > 1}>
        <p class="probability-help">{t("probability.stride", { k: props.chart!.stride })}</p>
      </Show>
    </div>
  );
}
