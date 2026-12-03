// Alle tekster i grensesnittet går gjennom `t()`.
import { createSignal } from "solid-js";
import { stored, store } from "../storage";
import en from "./en.json";
import nb from "./nb.json";
import nn from "./nn.json";

export type Key = keyof typeof nb;
export type Language = "nb" | "nn" | "en";

// Typen krever at alle språk har alle nøklene.
const DICTIONARIES: Record<Language, Record<Key, string>> = { nb, nn, en };

export const LANGUAGES: { id: Language; name: string }[] = [
  { id: "nb", name: "Bokmål" },
  { id: "nn", name: "Nynorsk" },
  { id: "en", name: "English" },
];

const [language, setSignal] = createSignal<Language>(
  stored("language", (v) => v in DICTIONARIES, "nb") as Language,
);

export { language };

export function setLanguage(next: Language) {
  setSignal(next);
  store("language", next);
}

export function t(key: Key, params: Record<string, string | number> = {}): string {
  return DICTIONARIES[language()][key].replace(/\{(\w+)\}/g, (all, name) =>
    name in params ? String(params[name]) : all,
  );
}

/** Feil fra motoren: oversettes ut fra koden, ellers vises meldingen som den er. */
export function errorText(error: { code: string; name: string | null; message: string }): string {
  const key = `error.${error.code}`;
  return key in nb ? t(key as Key, { name: error.name ?? "" }) : error.message;
}
