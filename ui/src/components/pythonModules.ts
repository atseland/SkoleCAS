// Navnene i modulene editoren kjenner (pythonMembers.json, lages av `pnpm members`), som forslag
// etter punktum. Lastes først når eleven skriver `modul.` (dynamisk import i pythonCompletion.ts),
// så hovedpakken ikke vokser.
//
// Rekkefølge: navnene som står i oppslaget (pythonHelp.json: np.linspace, plt.xlabel …) først,
// deretter resten alfabetisk. Delene av et ord som passer, teller mer enn dette (CodeMirrors egen
// rangering), så `np.lin` gir linspace før linalg, men `np.li` aldri `polyfit` før `linalg`.
import type { Completion } from "@codemirror/autocomplete";
import { pythonLanguage } from "@codemirror/lang-python";
import help from "./pythonHelp.json";
import { importsIn } from "./pythonImports";
import data from "./pythonMembers.json";

type Kind = "function" | "class" | "module" | "constant";
const members = data as Record<string, Partial<Record<Kind, string[]>>>;

/** CodeMirrors navn på typene (blir klassen på forslaget). */
const TYPES: Record<Kind, string> = {
  function: "function",
  class: "class",
  module: "namespace",
  constant: "constant",
};

/** Boost for navn fra oppslaget. CodeMirror trekker 100–1100 for dårligere treff, så dette ordner bare like gode treff. */
const COMMON = 50;

/** `modul.navn` for alt som står i oppslaget, med aliasene fra gruppenes import-linjer (np, plt, stats …). */
const common = (() => {
  const imports = new Map<string, string>();
  for (const group of help.groups) {
    if (!("import" in group) || !group.import) continue;
    const tree = pythonLanguage.parser.parse(group.import);
    for (const [alias, module] of importsIn(tree, (from, to) => group.import.slice(from, to)))
      imports.set(alias, module);
  }
  const names = new Set<string>();
  for (const entry of help.entries) {
    for (const name of [entry.name, ...entry.aliases]) {
      const match = /^([A-Za-z_][\w.]*)\.(\w+)$/.exec(name);
      if (!match) continue;
      const [first, ...rest] = match[1].split(".");
      names.add([imports.get(first) ?? first, ...rest, match[2]].join("."));
    }
  }
  return names;
})();

const cache = new Map<string, Completion[] | null>();

/** Forslagene for `modul.` (fullt modulnavn, som numpy.random), eller null om modulen er ukjent. */
export function membersOf(module: string): Completion[] | null {
  if (cache.has(module)) return cache.get(module) ?? null;
  const options: Completion[] = [];
  const seen = new Set<string>();
  for (const [kind, names] of Object.entries(members[module] ?? {}) as [Kind, string[]][]) {
    for (const label of names) {
      seen.add(label);
      options.push({
        label,
        type: TYPES[kind],
        boost: common.has(`${module}.${label}`) ? COMMON : 0,
      });
    }
  }
  // Undermoduler med egne lister: `scipy.` gir stats, optimize og integrate selv om scipy ikke har en liste.
  for (const name of Object.keys(members)) {
    const label = name.startsWith(module + ".") ? name.slice(module.length + 1) : "";
    if (label && !label.includes(".") && !seen.has(label))
      options.push({ label, type: "namespace" });
  }
  const result = options.length ? options : null;
  cache.set(module, result);
  return result;
}
