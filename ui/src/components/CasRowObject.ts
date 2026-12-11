// Objektet en CAS-rad eier: det raden viser i grafikken. Alle radfunksjonene (glider, egenskaper,
// nytt navn, dupliser, analyse, verditabell) finner objektet her, og bare her.
import { type CasRow as CasRowDto, type ObjectDto } from "../api";
import { objects } from "../state";

/**
 * Objektet rad `slot` eier, funnet med id-en motoren gir på raden (`object`), eller `undefined`.
 * Også en vist rad uten navn (`x^2 + y^2 = 9`) har objektet sitt.
 */
export function rowObject(slot: CasRowDto | undefined): ObjectDto | undefined {
  const id = slot?.object;
  // Motoren utelater feltet når raden ikke eier noe (`skip_serializing_if`), den sender aldri `null`.
  if (id === undefined) return undefined;
  return objects().find((o) => o.id === id);
}
