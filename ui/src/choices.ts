// Det brukeren har valgt i grensesnittet og som huskes i nettleseren mellom øktene: ett sted for
// nøklene, formatet og lagringen. Språk og tema eier motoren (`AppSettings`, se prefs.ts); her er de
// en buffer som gjelder før den har svart. Valg som hører til et dokument, ligger i Rust.
//
// Modulen importerer bare solid-js og konstantene fra Rust, så alle andre kan bruke den.
import { createSignal, type Accessor } from "solid-js";
import { LANGUAGES, THEMES, type Language, type Theme } from "./generated/contract";
export { THEMES, type Language, type Theme };

interface Format<T> {
  /** `undefined` når teksten ikke er et gyldig valg. */
  read: (text: string) => T | undefined;
  write: (value: T) => string;
}

/** Valget `key` (lagret som `skolecas.<key>`). Lagringen kan være stengt, så alt tåler at den
 * svikter; da gjelder valget bare denne økten. */
function remembered<T>(
  key: string,
  fallback: T,
  format: Format<T>,
): [Accessor<T>, (next: T) => void] {
  let initial = fallback;
  try {
    const text = localStorage.getItem(`skolecas.${key}`);
    if (text !== null) initial = format.read(text) ?? fallback;
  } catch {
    // Standardvalget gjelder.
  }
  // Valgene er aldri funksjoner; en funksjon ville gitt et avledet signal i Solid 2.
  const [value, setValue] = createSignal<T>(initial as Exclude<T, Function>);
  const choose = (next: T) => {
    setValue(() => next);
    try {
      localStorage.setItem(`skolecas.${key}`, format.write(next));
    } catch {
      // Valget gjelder bare denne økten.
    }
  };
  return [value, choose];
}

const oneOf = <T extends string>(all: readonly T[]): Format<T> => ({
  read: (text) => all.find((value) => value === text),
  write: (value) => value,
});

const onOff: Format<boolean> = {
  read: (text) => (text === "on" ? true : text === "off" ? false : undefined),
  write: (on) => (on ? "on" : "off"),
};

const texts: Format<string[]> = {
  read: (text) => {
    try {
      const list: unknown = JSON.parse(text);
      return Array.isArray(list)
        ? list.filter((v): v is string => typeof v === "string")
        : undefined;
    } catch {
      return undefined;
    }
  },
  write: JSON.stringify,
};

export const [language, rememberLanguage] = remembered<Language>(
  "language",
  "nb",
  oneOf(LANGUAGES),
);

export const [theme, rememberTheme] = remembered<Theme>("theme", "system", oneOf(THEMES));

/** Strekmønster og punktmerke i tillegg til farge. */
export const [patterns, setPatterns] = remembered("patterns", true, onOff);

/** `auto` til skjermtastaturet selv er åpnet eller lukket. */
export type KeyboardChoice = "auto" | "open" | "closed";
export const [keyboardChoice, setKeyboardChoice] = remembered<KeyboardChoice>(
  "keyboard",
  "auto",
  oneOf(["auto", "open", "closed"]),
);

/** Talltastene ved siden av funksjonstastene i kalkulatoren. */
export const [numberKeys, setNumberKeys] = remembered("calc.numberKeys", false, onOff);

/** Forslagene brukeren sist har valgt. */
export const [recentHelp, setRecentHelp] = remembered<string[]>("help.recent", [], texts);

/** Besvarelsen vises som panel til høyre (docs/besvarelse.md U2). */
export const [answersOpen, setAnswersOpen] = remembered("answers.open", false, onOff);

/** Verktøyene brukeren har festet i verktøykolonnen, i den rekkefølgen de ble festet. */
export const [pinnedTools, setPinnedTools] = remembered<string[]>("tools.pinned", [], texts);

/** Verktøyene som er brukt sist, det nyeste først («Sist brukt»). */
export const [recentTools, setRecentTools] = remembered<string[]>("tools.recent", [], texts);

/** Varianten som sist ble valgt for hvert kjerneverktøy med flere varianter. */
export const [chosenVariants, setChosenVariants] = remembered<string[]>(
  "tools.variants",
  [],
  texts,
);
