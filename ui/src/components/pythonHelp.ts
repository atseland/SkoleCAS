// Python-kategorien i SkoleCAS' kommandohjelp (F1): de navnene elevene faktisk bruker, med kort
// forklaring, skrivemåter og små, hele programmer som eksempler. Bare oppslag; ingenting her
// fullfører eller setter inn kode av seg selv; eksempler settes inn bare med et bevisst klikk.
//
// Hvorfor denne formen:
// - Det oppløste resultatet (`PythonHelp`) speiler `Help` i SkoleCAS' helpApi.ts: id, name,
//   aliases, category, description, signatures og examples. Dialogen kan da vise Python-oppføringer
//   med samme mal som de andre. Det som skiller seg ut, er bevisst: kategorien er alltid "python",
//   `group` deler kategorien i underoverskrifter (math, numpy, …), signaturer har ingen felt
//   (Python kjører bare i editoren), og et eksempel er et helt program (`code`) i stedet for én
//   linje med oppsett, med `answers` til input() når programmet spør.
// - Tekstene ligger i JSON med nb, nn og en side om side, slik `text: [nb, nn, en]` i registry.rs,
//   og ikke i i18n: de er innhold, ikke grensesnitt, og må kunne flyttes inn i registeret senere.
// - Koden lagres som linjer, så JSON-fila er lett å lese og rette. Programmer uten tekst til
//   eleven er like på alle språk; har de tekst (ledetekster, svar, titler), har de én versjon per
//   språk.
// - Skrivemåtene er Python, ikke oversatt: navnene på parametrene er Pythons egne der eleven kan
//   skrive dem (sep=, bins=, ddof=, p0=), ellers korte matematiske navn (x, a, b, n).
//
// e2e/help.test.mjs kjører hvert eksempel i appen og sjekker at alle tekster finnes på alle språk.
import type { Language } from "../i18n";
import data from "./pythonHelp.json";

export type Localized<T> = Record<Language, T>;

export type PythonHelpGroup =
  | "basics"
  | "flow"
  | "lists"
  | "math"
  | "random"
  | "numpy"
  | "plot"
  | "scipy";

/** Slik oppføringene ligger i pythonHelp.json. */
export interface PythonHelpSource {
  groups: { id: PythonHelpGroup; name: Localized<string>; import?: string }[];
  entries: {
    id: string;
    name: string;
    aliases: string[];
    group: PythonHelpGroup;
    description: Localized<string>;
    signatures: { label: string }[];
    examples: { code: string[] | Localized<string[]>; answers?: string[] }[];
  }[];
}

export interface PythonExample {
  /** Nummeret til eksempelet i oppføringen. */
  index: number;
  /** Et helt program som kan limes inn og kjøres. */
  code: string;
  /** Svar til input(), i rekkefølge. Tom når programmet ikke spør. */
  answers: string[];
}

/** Én oppføring på ett språk; samme form som `Help` i SkoleCAS. */
export interface PythonHelp {
  id: string;
  name: string;
  aliases: string[];
  category: "python";
  group: PythonHelpGroup;
  description: string;
  signatures: { label: string }[];
  examples: PythonExample[];
}

export interface PythonHelpGroupInfo {
  id: PythonHelpGroup;
  name: string;
  /** Linjen programmet trenger for å bruke navnene i gruppen. */
  import: string | null;
}

export const PYTHON_HELP = data as PythonHelpSource;

function resolve(entry: PythonHelpSource["entries"][number], language: Language): PythonHelp {
  return {
    id: entry.id,
    name: entry.name,
    aliases: entry.aliases,
    category: "python",
    group: entry.group,
    description: entry.description[language],
    signatures: entry.signatures,
    examples: entry.examples.map((example, index) => ({
      index,
      code: (Array.isArray(example.code) ? example.code : example.code[language]).join("\n"),
      answers: example.answers ?? [],
    })),
  };
}

/** Alle oppføringene på ett språk, gruppe for gruppe. */
export function pythonHelp(language: Language): PythonHelp[] {
  return PYTHON_HELP.entries.map((entry) => resolve(entry, language));
}

/** Oppføringen med denne id-en eller dette navnet (også et alias), eller null. */
export function pythonHelpEntry(name: string, language: Language): PythonHelp | null {
  const entry =
    PYTHON_HELP.entries.find((e) => e.id === name) ??
    PYTHON_HELP.entries.find((e) => e.name === name || e.aliases.includes(name));
  return entry ? resolve(entry, language) : null;
}

/** Gruppene i rekkefølge, med navn på ett språk. */
export function pythonHelpGroups(language: Language): PythonHelpGroupInfo[] {
  return PYTHON_HELP.groups.map((g) => ({
    id: g.id,
    name: g.name[language],
    import: g.import ?? null,
  }));
}
