// All tekst brukeren ser i grensesnittet, står i språkfilene. Testen leser kildene (ingen
// nettleser) og finner strenger og JSX-tekst som ser ut som tekst til brukeren. Den bygger på
// kjennetegn, så et nytt unntak føres i listene under.
import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, relative, resolve } from "node:path";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

const ui = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const ts = createRequire(join(ui, "package.json"))("typescript-api");

/**
 * Mapper uten egne tekster: ordlistene selv, filene Rust skriver, og selvtesten av appen, som
 * skriver til terminalen og ikke til eleven (docs/python-selvtest.md).
 */
const SKIPPED = ["i18n", "generated", "styles", "selftest"];

/** Det samme på alle språk: appens navn og ord i inntastingsspråket. */
const NAMES = new Set(["SkoleCAS", "ans"]);

/** Tastenavn (`KeyboardEvent.key`) og plattformen, som er ett ord med stor forbokstav. */
const KEYS = new Set([
  "Alt",
  "Backspace",
  "Control",
  "Delete",
  "End",
  "Enter",
  "Escape",
  "Home",
  "Mac",
  "Meta",
  "PageDown",
  "PageUp",
  "Shift",
  "Space",
  "Tab",
]);

/** Attributtene som vises eller leses opp. */
const SHOWN_ATTRIBUTES = new Set([
  "alt",
  "aria-description",
  "aria-label",
  "aria-roledescription",
  "aria-valuetext",
  "placeholder",
  "title",
]);

/** Feltene i et objekt som gjerne havner på skjermen. */
const SHOWN_FIELDS = new Set(["description", "heading", "label", "message", "text", "title"]);

/** Kallene som bare skriver til loggen. */
const LOGGING = /^(console\.\w+|logError|warned)$/;

const WORD = /\p{L}{2,}/u;
const NORWEGIAN = /[æøåÆØÅ]/;
/** En setning eller et ledd: stor forbokstav og flere ord, eller vanlige småord. */
const PROSE = [
  /^\p{Lu}\p{Ll}*,? \p{Ll}{2,}/u,
  /(^| )(ikke|ikkje|kunne|eller|med|til|som|ingen|the|not|could|with|your) /i,
];

/** Tekstene i `source` som skulle stått i en språkfil, med linjenummer. */
export function hardcoded(name, source) {
  const kind = name.endsWith("x") ? ts.ScriptKind.TSX : ts.ScriptKind.TS;
  const file = ts.createSourceFile(name, source, ts.ScriptTarget.Latest, true, kind);
  const found = [];
  const report = (node, text) => {
    const { line } = file.getLineAndCharacterOfPosition(node.getStart());
    found.push(`${name}:${line + 1}: ${JSON.stringify(text.trim().slice(0, 80))}`);
  };

  /** Brukes teksten bare i loggen, eller er den ikke tekst (import, type)? */
  const exempt = (node) => {
    for (let at = node; at.parent; at = at.parent) {
      const parent = at.parent;
      if (ts.isImportDeclaration(parent) || ts.isExportDeclaration(parent)) return true;
      if (ts.isLiteralTypeNode(parent)) return true;
      if (ts.isCallExpression(parent) && LOGGING.test(parent.expression.getText())) return true;
      // Ordlisten for oppstartsfeil står utenfor i18n med vilje, se crash.ts.
      if (
        ts.isVariableDeclaration(parent) &&
        name === "crash.ts" &&
        parent.name.getText() === "FAILED"
      )
        return true;
      // Pythons egen feilmelding på engelsk; pythonErrors.ts kjenner den igjen og forklarer den.
      if (
        ts.isVariableDeclaration(parent) &&
        name === "python/worker.ts" &&
        parent.name.getText() === "INPUT_UNAVAILABLE"
      )
        return true;
    }
    return false;
  };

  const shown = (node) => {
    const parent = node.parent;
    if (ts.isJsxAttribute(parent)) return SHOWN_ATTRIBUTES.has(parent.name.getText());
    if (ts.isJsxExpression(parent)) {
      if (ts.isJsxAttribute(parent.parent))
        return SHOWN_ATTRIBUTES.has(parent.parent.name.getText());
      return true;
    }
    // Greinene i `{betingelse ? "…" : "…"}` og `{a || "…"}`.
    if (ts.isConditionalExpression(parent) && node !== parent.condition) return shown(parent);
    if (
      ts.isBinaryExpression(parent) &&
      ["||", "??", "&&"].includes(parent.operatorToken.getText())
    )
      return shown(parent);
    return false;
  };

  const field = (node) =>
    ts.isPropertyAssignment(node.parent) &&
    node === node.parent.initializer &&
    SHOWN_FIELDS.has(node.parent.name.getText());

  const check = (node, text) => {
    const trimmed = text.trim();
    if (!WORD.test(trimmed) || NAMES.has(trimmed) || KEYS.has(trimmed) || exempt(node)) return;
    if (
      NORWEGIAN.test(trimmed) ||
      PROSE.some((pattern) => pattern.test(trimmed)) ||
      shown(node) ||
      (field(node) && /^\p{Lu}\p{Ll}{2,}/u.test(trimmed))
    )
      report(node, trimmed);
  };

  (function visit(node) {
    if (ts.isJsxText(node)) {
      const text = node.text.trim();
      if (WORD.test(text) && !NAMES.has(text)) report(node, text);
    } else if (ts.isStringLiteralLike(node)) check(node, node.text);
    else if (ts.isTemplateExpression(node)) {
      // De faste delene samlet, med et mellomrom der verdiene settes inn.
      const parts = [node.head.text, ...node.templateSpans.map((span) => span.literal.text)];
      check(node, parts.join(" ").replace(/\s+/g, " "));
    }
    ts.forEachChild(node, visit);
  })(file);
  return found;
}

function sources(folder, found = []) {
  for (const name of readdirSync(folder)) {
    const path = join(folder, name);
    if (statSync(path).isDirectory()) {
      if (!SKIPPED.includes(name)) sources(path, found);
    } else if (/\.tsx?$/.test(name)) found.push(path);
  }
  return found;
}

describe("Tekst utenfor språkfilene", () => {
  it("finnes ikke i grensesnittets kilder", () => {
    const src = join(ui, "src");
    const files = sources(src);
    assert.ok(files.length > 50, "kildene er lest");
    const found = files.flatMap((path) =>
      hardcoded(relative(src, path), readFileSync(path, "utf8")),
    );
    assert.deepEqual(found, [], `flytt tekstene til src/i18n:\n${found.join("\n")}`);
  });

  it("blir funnet der den kan snike seg inn", () => {
    const cases = [
      "const a = <button>Lagre</button>;",
      'const a = <input placeholder="skriv her" />;',
      'const a = <p>{ready() ? "ferdig" : t("x")}</p>;',
      'const a = { label: "Lagre" };',
      'warnUser(() => "Kunne ikke lagre");',
      "const a = `Rad ${n} av ${m}`;",
      'const a = "blåbær";',
    ];
    for (const source of cases) assert.equal(hardcoded("x.tsx", source).length, 1, source);
  });

  it("lar kode, loggmeldinger og oversatt tekst være", () => {
    const source = `
      import x from "./y";
      type K = "Løs";
      console.warn("Kunne ikke:", reason);
      const a = <div class="panel-body scroll" aria-label={t("app.name")}>SkoleCAS</div>;
      const key = event.key === "Escape" ? "ctrl" : "";
    `;
    assert.deepEqual(hardcoded("x.tsx", source), []);
  });
});
