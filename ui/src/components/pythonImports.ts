// Hvilke moduler navnene i elevens kode står for, lest fra syntakstreet: `import numpy as np` gir
// np → numpy, `from scipy import optimize as opt` gir opt → scipy.optimize, `import math` gir
// math → math. Brukes av navneforslagene etter punktum (pythonCompletion.ts).
import type { syntaxTree } from "@codemirror/language";

type Tree = ReturnType<typeof syntaxTree>;

export type Imports = Map<string, string>;

const cache = new WeakMap<Tree, Imports>();

/** Alle import-setninger i koden, også inne i funksjoner. Relative importer og `*` hoppes over. */
export function importsIn(tree: Tree, text: (from: number, to: number) => string): Imports {
  const known = cache.get(tree);
  if (known) return known;
  const imports: Imports = new Map();
  tree.iterate({
    enter(node) {
      if (node.name !== "ImportStatement") return;
      const tokens: { name: string; text: string }[] = [];
      const cursor = node.node.cursor();
      if (cursor.firstChild()) {
        do tokens.push({ name: cursor.name, text: text(cursor.from, cursor.to) });
        while (cursor.nextSibling());
      }
      read(tokens, imports);
      return false;
    },
  });
  cache.set(tree, imports);
  return imports;
}

function read(tokens: { name: string; text: string }[], imports: Imports) {
  const at = tokens.findIndex((t) => t.name === "import");
  if (at < 0) return;
  let base = "";
  if (tokens[0].name === "from") {
    base = tokens
      .slice(1, at)
      .map((t) => t.text)
      .join("");
    if (!base || base.startsWith(".")) return;
  }
  // Leddene etter `import`, delt på komma: navn med punktum og eventuelt `as alias`.
  let parts: string[] = [];
  let alias: string | null = null;
  let afterAs = false;
  const finish = () => {
    if (parts.length) {
      if (base) imports.set(alias ?? parts[parts.length - 1], `${base}.${parts.join(".")}`);
      else if (alias) imports.set(alias, parts.join("."));
      else imports.set(parts[0], parts[0]);
    }
    parts = [];
    alias = null;
    afterAs = false;
  };
  for (const token of tokens.slice(at + 1)) {
    if (token.name === ",") finish();
    else if (token.name === "as") afterAs = true;
    else if (token.name === "VariableName") {
      if (afterAs) alias = token.text;
      else parts.push(token.text);
    }
  }
  finish();
}
