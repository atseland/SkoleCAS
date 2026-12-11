// Linjene under et svar. Motoren bestemmer hvilke linjer som vises og med hvilket tegn; her settes
// de bare opp.
import { For, Show } from "solid-js";
import type { ResultLine, ResultSign } from "../api";
import { t, type Key } from "../i18n";
import Formula from "./Formula";

export const SIGNS: Record<ResultSign, { latex: string; lead: Key }> = {
  equals: { latex: "=", lead: "a11y.equals" },
  approx: { latex: "\\approx", lead: "a11y.approx" },
  gives: { latex: "\\rightarrow", lead: "a11y.gives" },
  check: { latex: "\\checkmark", lead: "a11y.gives" },
};

export function ResultFormula(props: { line: ResultLine; space?: string }) {
  const sign = () => SIGNS[props.line.sign];
  return (
    <Formula
      latex={`${props.space ?? ""}${sign().latex} ${props.line.value.latex}`}
      text={props.line.value.text}
      lead={sign().lead}
    />
  );
}

export default function ResultLines(props: { lines: ResultLine[]; space?: string }) {
  return (
    <For keyed={false} each={props.lines}>
      {(line) => (
        <div class="result-line" data-sign={line().sign}>
          <ResultFormula line={line()} space={props.space} />
          {/* Betingelsen som gjelder alle løsningene: under svaret, og leses etter det. */}
          <Show when={line().condition}>
            {(condition) => (
              <div class="result-condition">
                <Formula
                  latex={`${props.space ?? ""}\\text{${t("cas.condition")} } ${condition().latex}`}
                  text={condition().text}
                />
              </div>
            )}
          </Show>
        </div>
      )}
    </For>
  );
}
