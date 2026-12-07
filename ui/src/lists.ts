// Visning av ja/nei-svar (`ErParallell`, `ErVinkelrett`, sammenligninger i CAS) på grensesnittets språk.
import type { ResultLine, Value } from "./api";
import { t } from "./i18n";

export function booleanValue(object: { boolean?: boolean | null }): Value | null {
  if (object.boolean === undefined || object.boolean === null) return null;
  const text = t(object.boolean ? "lists.true" : "lists.false");
  return { text, latex: `\\text{${text}}` };
}

/** Linjene en CAS-rad står med; en avgjort sammenligning skrives sann eller usann. */
export function rowLines(row: { boolean?: boolean | null; result: ResultLine[] }): ResultLine[] {
  const answer = booleanValue(row);
  return answer ? [{ sign: "gives", value: answer }] : row.result;
}
