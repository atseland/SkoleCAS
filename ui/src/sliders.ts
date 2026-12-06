// Glidere lages bare når brukeren ber om det: en inntasting med navn som ikke er definert, avvises,
// og feilen har en knapp som sender den samme inntastingen på nytt med valget på.
import type { EngineError } from "./generated/dto";
import { t } from "./i18n";

/** Navnene en avvist inntasting ville laget glidere av; tom for alle andre feil. */
export function undefinedNames(error: EngineError): string[] {
  if (!error.code.startsWith("geo.undefinedName")) return [];
  const names = error.params?.names;
  return Array.isArray(names) ? names.filter((n): n is string => typeof n === "string") : [];
}

/** Teksten på knappen: «Lag glidere a, b». */
export const makeSlidersLabel = (names: string[]) =>
  t(names.length === 1 ? "algebra.makeSlider" : "algebra.makeSliders", { names: names.join(", ") });
