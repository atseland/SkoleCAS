// Alle tekster i grensesnittet går gjennom `t()`.
import { createSignal } from "solid-js";
import { stored, store } from "../storage";
import en from "./en.json";
import enErrors from "./errors/en.json";
import nb from "./nb.json";
import nbErrors from "./errors/nb.json";
import nn from "./nn.json";
import nnErrors from "./errors/nn.json";

// Feiltekstene står for seg i `errors/`; motoren bygger inn bokmålsfilen derfra.
export type Key = keyof typeof nb | keyof typeof nbErrors;
export type Language = "nb" | "nn" | "en";

// Typen krever at alle språk har alle nøklene.
const DICTIONARIES: Record<Language, Record<Key, string>> = {
  nb: { ...nb, ...nbErrors },
  nn: { ...nn, ...nnErrors },
  en: { ...en, ...enErrors },
};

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

/** En verdi i en feilmelding: data som er lik på alle språk, en del som oversettes, eller flere. */
export type ErrorParam = string | ErrorMessage | ErrorParam[];
export interface ErrorMessage {
  code: string;
  params?: Record<string, ErrorParam>;
}
/** En feil fra motoren, se `ErrorDto` i Rust. `message` er teksten på bokmål. */
export interface EngineError extends ErrorMessage {
  message: string;
}

/** Teksten på valgt språk, eller `undefined` når en av kodene er ukjent. */
function translated(error: ErrorMessage): string | undefined {
  const key = `error.${error.code}`;
  if (!(key in nbErrors)) return undefined;
  const params: Record<string, string> = {};
  for (const [name, value] of Object.entries(error.params ?? {})) {
    const text = paramText(value);
    if (text === undefined) return undefined;
    params[name] = text;
  }
  return t(key as Key, params);
}

function paramText(value: ErrorParam): string | undefined {
  if (typeof value === "string") return value;
  if (!Array.isArray(value)) return translated(value);
  const parts = value.map(paramText);
  return parts.includes(undefined) ? undefined : parts.join(", ");
}

/** Feil fra motoren: oversettes ut fra koden, ellers vises reserveteksten. */
export const errorText = (error: EngineError): string => translated(error) ?? error.message;
