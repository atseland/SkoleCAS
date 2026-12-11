// Det som bare skal finnes ett sted i grensesnittet, og det som må holdes i takt for hånd. Testen
// leser kildene (ingen nettleser). Et nytt unntak føres i listene under, med begrunnelse.
import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

const ui = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const read = (path) => readFileSync(join(ui, path), "utf8");

function files(folder, wanted) {
  return readdirSync(join(ui, folder)).flatMap((name) => {
    const path = join(folder, name);
    if (statSync(join(ui, path)).isDirectory()) {
      return name === "generated" ? [] : files(path, wanted);
    }
    return wanted.test(name) ? [path] : [];
  });
}
const sources = files("src", /\.tsx?$/);

/** Filene der `pattern` står. */
const holding = (pattern) => sources.filter((path) => pattern.test(read(path))).sort();

/** Reglene i et stilark: velger, omsluttende `@`-regler og erklæringene. */
function rules(path) {
  const found = [];
  const open = [];
  let text = "";
  for (const c of read(path).replace(/\/\*[\s\S]*?\*\//g, "")) {
    if (c === "{") {
      open.push(text.trim());
      text = "";
    } else if (c === "}") {
      const selector = open.pop();
      if (selector && !selector.startsWith("@")) {
        const declarations = text
          .split(";")
          .filter((d) => d.includes(":"))
          .map((d) => [d.slice(0, d.indexOf(":")).trim(), d.slice(d.indexOf(":") + 1).trim()]);
        for (const one of selector.split(/,(?![^(]*\))/)) {
          found.push({
            selector: one.trim().replace(/\s+/g, " "),
            within: open.join(" "),
            declarations: new Map(declarations),
          });
        }
      }
      text = "";
    } else text += c;
  }
  return found;
}

describe("Felles byggeklosser (FE-14)", () => {
  const only = (pattern, ...allowed) =>
    assert.deepEqual(
      holding(pattern),
      allowed.sort((a, b) => (a < b ? -1 : a > b ? 1 : 0)),
      String(pattern),
    );

  it("spør nettleseren om skrift, oppløsning og bilder av lerreter ett sted", () => {
    only(/devicePixelRatio/, "src/canvas.ts");
    // Autoforslaget måler hele skriften i et inntastingsfelt; det er noe annet.
    only(/getComputedStyle\([^)]*\)\.fontFamily/, "src/canvas.ts");
    // Python-panelet lagrer og kopierer sine egne bilder (turtle, resultatark) og er ikke grafikken.
    only(
      /\.toDataURL\(|\.toBlob\(|new ClipboardItem/,
      "src/canvas.ts",
      "src/python/sheetImage.ts",
      "src/python/store.ts",
      "src/python/turtleScene.ts",
    );
    only(/data:image\/svg\+xml/, "src/canvas.ts");
    only(/width: 900, height: 600/, "src/canvas.ts");
  });

  it("har knappene for hjem og zoom ett sted", () => {
    only(/graphics\.zoomIn/, "src/components/ViewCorner.tsx");
    only(/graphics\.zoomOut/, "src/components/ViewCorner.tsx");
  });

  it("har ikon, navn og veiledning til hvert verktøy i verktøylistene", () => {
    const layout = read("src/layout.ts");
    const icons = read("src/components/Icon.tsx");
    const texts = Object.fromEntries(
      ["nb", "nn", "en"].map((l) => [l, JSON.parse(read(`src/i18n/${l}.json`))]),
    );
    const apps = layout.slice(
      layout.indexOf("export const PRESETS"),
      layout.indexOf("const presets ="),
    );
    const [flat, space] = [
      apps.slice(0, apps.indexOf("threeD:")),
      apps.slice(apps.indexOf("threeD:")),
    ];
    const tools = (text) =>
      [...text.matchAll(/tools: \[([^\]]*)\]/g)].flatMap((m) =>
        [...m[1].matchAll(/"(\w+)"/g)].map((n) => n[1]),
      );
    /** @type {[string[], string][]} */
    const groups = [
      [tools(flat).concat("move"), "hint."],
      [tools(space), "space.hint."],
    ];
    for (const [ids, hint] of groups) {
      assert.ok(ids.length > 5);
      for (const id of ids) {
        assert.match(icons, new RegExp(`^  ${id}: `, "m"), `ikon for ${id}`);
        for (const [language, text] of Object.entries(texts)) {
          assert.ok(text[`tool.${id}`], `${language}: tool.${id}`);
          if (id !== "move") assert.ok(text[hint + id], `${language}: ${hint}${id}`);
        }
      }
    }
  });
});

describe("Konstanter og CSS med én kilde (FE-15)", () => {
  const sheets = ["src/styles.css", ...files("src/styles", /\.css$/)];

  it("definerer ikke en egenskap i styles.css på nytt for den samme velgeren", () => {
    const base = new Map();
    for (const rule of rules("src/styles.css")) {
      const key = `${rule.within}|${rule.selector}`;
      base.set(key, new Set([...(base.get(key) ?? []), ...rule.declarations.keys()]));
    }
    const again = sheets.slice(1).flatMap((path) =>
      rules(path)
        .filter((r) => !r.selector.startsWith(":root"))
        .flatMap((r) =>
          [...r.declarations.keys()]
            .filter((property) => base.get(`${r.within}|${r.selector}`)?.has(property))
            .map((property) => `${path}: ${r.selector} { ${property} }`),
        ),
    );
    assert.deepEqual(again, []);
  });

  it("har det mørke temaet likt for systemvalget og det valgte", () => {
    // CSS kan ikke dele blokkene, så de sammenlignes.
    for (const path of sheets) {
      const found = rules(path);
      /** Erklæringene under temaets rot, med resten av velgeren foran egenskapen. */
      const under = (root, wanted) =>
        Object.fromEntries(
          found
            .filter((r) => wanted(r.within) && r.selector.startsWith(root))
            .flatMap((r) =>
              [...r.declarations].map(([k, v]) => [`${r.selector.slice(root.length)} ${k}`, v]),
            ),
        );
      const system = under(
        ':root:not([data-theme="light"])',
        (within) => within === "@media (prefers-color-scheme: dark)",
      );
      const chosen = under(':root[data-theme="dark"]', (within) => within === "");
      assert.deepEqual(chosen, system, path);
    }
  });

  it("bruker de samme fargene i bildefilene fra motoren som i det lyse temaet", () => {
    // SVG og PNG lages i Rust, som ikke leser stilarkene.
    const light = new Map(
      ["src/design/tokens.css", ...sheets].flatMap((path) =>
        rules(path)
          .filter(
            (r) =>
              r.within === "" && (r.selector === ":root" || r.selector === '[data-theme="light"]'),
          )
          .flatMap((r) => [...r.declarations]),
      ),
    );
    // Stilarkene peker på designets tokens (var(--flate)); bildefilene vil ha den ferdige verdien.
    const resolved = (name) => {
      let value = light.get(name);
      for (let i = 0; i < 5 && /^var\((--[\w-]+)\)$/.test(value ?? ""); i++)
        value = light.get(value.slice(4, -1));
      return value;
    };
    const svg = read("../crates/skolecas-api/src/svg.rs");
    const palette = [...svg.matchAll(/\("(--[\w-]+)", "(#[0-9a-f]{6})"\)/g)];
    assert.ok(palette.length > 10);
    for (const [, name, value] of palette) assert.equal(value, resolved(name), name);
    assert.equal(svg.match(/const INK: &str = "(#[0-9a-f]{6})"/)[1], resolved("--ink"));
  });

  it("skriver ikke temafargene inn i koden", () => {
    // Krasjskjermen vises uten stilark, logoen har sin egen hvite strek, og en egen bakgrunn er
    // en verdi i dokumentet. «Kopier som bilde» fra Python tegnes alltid lyst, uansett tema.
    const allowed = [
      "src/crash.ts",
      "src/components/Icon.tsx",
      "src/components/SettingsPreferences.tsx",
      "src/python/sheetImage.ts",
      // Python-figurene har en fast, fargeblindtrygg palett og en lys ramme uansett tema.
      "src/python/readableFigure.ts",
      "src/components/PythonFigure.tsx",
    ];
    assert.deepEqual(
      holding(/["'`]#(?:[0-9a-fA-F]{3}){1,2}["'`;]/).filter((p) => !allowed.includes(p)),
      [],
    );
    assert.doesNotMatch(read("src/space/snapshot.ts"), /"--(grid|axis|geo|ink|focus)/);
  });

  it("har skrift og plass til merkene i 3D ett sted, for visningen og bildet av den", () => {
    for (const { selector, declarations } of rules("src/styles/space.css")) {
      if (!/\.space-(label|point)$/.test(selector)) continue;
      for (const property of ["margin", "font-size", "font-weight"])
        assert.ok(!declarations.has(property), `${selector} { ${property} }`);
    }
  });

  it("har ingen merker igjen etter parallellarbeidet", () => {
    assert.deepEqual(holding(/\/\* *(dynamics|custom tools) *\*\/|fiksbølge/), []);
    assert.deepEqual(
      sheets.filter((p) => /fiksbølge/.test(read(p))),
      [],
    );
  });
});
