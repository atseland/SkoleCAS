// Det eleven kan gjøre med et objekt, delt av Utforsk (`AlgebraRow`) og CAS-raden som eier objektet
// (`CasRowExtras`): strekikonene i menyene, forslagene (nullpunkter, ekstremalpunkt …) og
// dupliser. Motoren gjør arbeidet; her står bare kallene og beskjedene etterpå.
import { api } from "./api";
import { t } from "./i18n";
import { change } from "./state";
import { inform } from "./toast";

/** Strekikonene i Analyser-menyen. */
export const ANALYSIS_ICONS: Record<string, string> = {
  roots: "M3 12h18M6 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0M14 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
  extrema: "M3 18c3-10 6-12 9-12s6 2 9 12M10 6a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
  intersections: "M3 20 21 4M3 6c6 0 12 6 18 14M9.3 12.6a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
  yIntercept: "M12 3v18M4 17c6-1 9-6 16-9M10 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
  derivative: "M4 18 20 6M14 6h6v6",
  integral: "M3 20c4-12 14-12 18 0z",
  table: "M3 4h18v16H3zM3 9.5h18M11 4v16",
  properties:
    "M4 6h9M17 6h3M4 12h3M11 12h9M4 18h11M19 18h1M13 6a2 2 0 1 0 4 0a2 2 0 1 0-4 0M7 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0M15 18a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
};

/** Strekikonene i objektmenyen. */
export const MENU_ICONS = {
  rename: "M4 20h4L19 9l-4-4L4 16z",
  duplicate: "M8 8h12v12H8zM16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2",
  trace: "M3 17c4-8 8-8 9-4s5 4 9-4",
  properties: ANALYSIS_ICONS.properties,
  delete: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13",
};

/**
 * Bruk forslaget `key` (f.eks. `extrema`) på objektet `id`. Hvordan søket gikk (numerisk i et
 * intervall, ufullstendig, ingen punkter), sies i en beskjed.
 */
export async function applySuggestion(id: number, key: string) {
  const result = await change(api.applySuggestion(id, key));
  if (!result) return;
  if (result.incomplete) {
    inform(() => t("suggest.incomplete"));
  } else if (result.searched) {
    const [from, to] = result.searched;
    inform(() => t(result.found ? "suggest.limited" : "suggest.noneLimited", { from, to }));
  } else if (result.created === 0) {
    inform(() => t(result.found ? "suggest.exists" : "suggest.none"));
  }
}

/** Lag en kopi av objektet `id` med nytt navn. */
export const duplicateObject = (id: number) => void change(api.duplicateObject(id));
