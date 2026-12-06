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

/** Hurtigtasten for knappen, slik `aria-keyshortcuts` skriver den. Samme tast i alle feltene. */
export const SLIDERS_SHORTCUT = "Shift+Enter";

/**
 * Skift+Enter i et felt der feilen med knappen «Lag glidere» vises, gjør det knappen gjør.
 * Uten en slik feil (eller med andre taster samtidig) gjør tasten det Enter gjør, så `false`.
 */
export function createSlidersKey(
  event: KeyboardEvent,
  error: EngineError | undefined,
  create: () => void,
): boolean {
  if (event.key !== "Enter" || !event.shiftKey || event.isComposing) return false;
  if (event.ctrlKey || event.metaKey || event.altKey) return false;
  if (!error || undefinedNames(error).length === 0) return false;
  // Uten dette sender skjemaet inntastingen en gang til.
  event.preventDefault();
  create();
  return true;
}
