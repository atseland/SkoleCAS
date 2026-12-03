// Visning av ja/nei-svar (`ErParallell`, `ErVinkelrett`) på grensesnittets språk.
import type { ObjectDto, Value } from "./api";
import { t } from "./i18n";

export function booleanValue(object: ObjectDto): Value | null {
  if (object.boolean === undefined) return null;
  const text = t(object.boolean ? "lists.true" : "lists.false");
  return { text, latex: `\\text{${text}}` };
}
