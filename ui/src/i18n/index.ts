// Alle tekster i grensesnittet går gjennom `t()`.
import { language, rememberLanguage, type Language } from "../choices";
import en from "./en.json";
import nb from "./nb.json";
import nn from "./nn.json";

export type Key = keyof typeof nb;

// Typen krever at alle språk har alle nøklene.
const DICTIONARIES: Record<Language, Record<Key, string>> = { nb, nn, en };

export const LANGUAGES: { id: Language; name: string }[] = [
  { id: "nb", name: "Bokmål" },
  { id: "nn", name: "Nynorsk" },
  { id: "en", name: "English" },
];

export { language, type Language };
export const setLanguage = rememberLanguage;

export function t(key: Key, params: Record<string, string | number> = {}): string {
  // En ukjent nøkkel, f.eks. satt sammen av en kode fra motoren, vises som den er.
  return (DICTIONARIES[language()][key] ?? key).replace(/\{(\w+)\}/g, (all, name) =>
    name in params ? String(params[name]) : all,
  );
}

/** Feil fra motoren: oversettes ut fra koden, ellers vises meldingen som den er. */
export function errorText(error: { code: string; name: string | null; message: string }): string {
  const key = `error.${error.code}`;
  return key in nb ? t(key as Key, { name: error.name ?? "" }) : error.message;
}
