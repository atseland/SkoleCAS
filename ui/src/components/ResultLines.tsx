// Linjene under et svar. Motoren bestemmer hvilke linjer som vises og med hvilket tegn; her settes
// de bare opp.
import { Index } from "solid-js";
import type { ResultLine, ResultSign } from "../api";
import type { Key } from "../i18n";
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
    <Index each={props.lines}>
      {(line) => (
        <div class="result-line" data-sign={line().sign}>
          <ResultFormula line={line()} space={props.space} />
        </div>
      )}
    </Index>
  );
}
