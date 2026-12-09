// Objektet en CAS-rad eier: det raden viser i grafikken. Alle radfunksjonene (glider, egenskaper,
// nytt navn, dupliser, analyse, verditabell) finner objektet her, og bare her.
import { type CasRow as CasRowDto, type ObjectDto } from "../api";
import { objects } from "../state";

/**
 * Objektet rad `slot` viser, eller `undefined`.
 *
 * Rad-DTO-en har i dag verken id eller navn på objektet raden viser (`Row::graphics` står bare i
 * motoren). Til den har det, finnes objektet bare for rader som definerer et navn og vises
 * (`a := 2`, `f(x) = x^2`, `c := Sirkel(A, B)`): objektet har da samme navn. En vist rad uten navn
 * (`x^2 + y^2 = 9`) får ikke objektet sitt her. Kommer `object` (id) på raden, byttes oppslaget ut.
 */
export function rowObject(slot: CasRowDto | undefined): ObjectDto | undefined {
  if (!slot?.shown || !slot.defines) return undefined;
  const name = slot.defines;
  return objects().find((o) => o.name === name);
}
