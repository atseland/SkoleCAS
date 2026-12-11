// Python-hjelpen (pythonHelp.json): alle tekster på alle språk, og hvert eksempel kjører uten feil
// i appen, med svar til input() der programmet spør.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, describe, test } from "node:test";
import { start } from "./python-harness.mjs";

const LANGUAGES = ["nb", "nn", "en"];
const help = JSON.parse(
  readFileSync(new URL("../src/components/pythonHelp.json", import.meta.url), "utf8"),
);

/** Programmene i et eksempel: ett felles, eller ett per språk (like versjoner kjøres én gang). */
function programs(example) {
  if (Array.isArray(example.code)) return [{ languages: "alle", code: example.code.join("\n") }];
  const found = new Map();
  for (const language of LANGUAGES) {
    const code = example.code[language].join("\n");
    found.set(code, [...(found.get(code) ?? []), language]);
  }
  return [...found].map(([code, languages]) => ({ languages: languages.join("+"), code }));
}

const filled = (text) => typeof text === "string" && text.trim() !== "";

describe("innholdet", () => {
  test("alle tekster finnes på bokmål, nynorsk og engelsk", () => {
    for (const group of help.groups) {
      for (const language of LANGUAGES)
        assert.ok(filled(group.name[language]), `${group.id}: navn på ${language}`);
    }
    for (const entry of help.entries) {
      for (const language of LANGUAGES) {
        assert.ok(filled(entry.description[language]), `${entry.id}: forklaring på ${language}`);
      }
      // Engelsk som er kopiert fra bokmål, er glemt.
      assert.notEqual(
        entry.description.en,
        entry.description.nb,
        `${entry.id}: engelsk er ikke oversatt`,
      );
      for (const [i, example] of entry.examples.entries()) {
        if (Array.isArray(example.code)) continue;
        for (const language of LANGUAGES) {
          assert.ok(
            Array.isArray(example.code[language]) && example.code[language].some(filled),
            `${entry.id} #${i + 1}: kode på ${language}`,
          );
        }
      }
    }
  });

  test("oppføringene er hele og entydige", () => {
    const groups = new Set(help.groups.map((g) => g.id));
    const names = new Map();
    for (const entry of help.entries) {
      assert.ok(groups.has(entry.group), `${entry.id}: ukjent gruppe ${entry.group}`);
      assert.ok(
        entry.signatures.length > 0 && entry.signatures.every((s) => filled(s.label)),
        `${entry.id}: skrivemåte`,
      );
      assert.ok(entry.examples.length > 0, `${entry.id}: eksempel`);
      for (const name of [entry.id, entry.name, ...entry.aliases]) {
        const owner = names.get(name);
        assert.ok(
          owner === undefined || owner === entry.id,
          `«${name}» brukes av både ${owner} og ${entry.id}`,
        );
        names.set(name, entry.id);
      }
      for (const example of entry.examples) {
        for (const { code } of programs(example)) {
          // Svarene må stemme med antall input() i programmet, ellers henger testen.
          const asks = code.match(/\binput\(/g)?.length ?? 0;
          assert.equal(example.answers?.length ?? 0, asks, `${entry.id}: svar til input()`);
          assert.doesNotMatch(code, /\bpandas\b/, `${entry.id}: pandas følger ikke med`);
        }
      }
    }
    assert.ok(
      help.entries.length >= 40 && help.entries.length <= 65,
      `${help.entries.length} oppføringer`,
    );
  });
});

describe("eksemplene kjører", () => {
  let app;
  before(async () => (app = await start()));
  after(() => app?.stop());

  for (const entry of help.entries) {
    for (const [i, example] of entry.examples.entries()) {
      for (const { languages, code } of programs(example)) {
        test(`${entry.id} #${i + 1} (${languages})`, async () => {
          await app.setCode(code);
          await app.run();
          for (const answer of example.answers ?? []) {
            const field = app.answerField();
            await field.waitFor();
            await field.fill(answer);
            await field.press("Enter");
            await field.waitFor({ state: "detached" });
          }
          await app.finished();
          const text = await app.output().innerText();
          const phase = await app.page.locator(".python-panel").getAttribute("data-phase");
          assert.notEqual(phase, "error", text);
          assert.equal(phase, "done", text);
          assert.doesNotMatch(text, /Warning/, text);
          if (/\bplt\.show\(\)/.test(code)) {
            assert.ok(
              (await app.output().locator(".python-figure img").count()) > 0,
              "ingen figur",
            );
          }
        });
      }
    }
  }

  test("ingen feil i konsollen", () => {
    assert.deepEqual(app.errors, []);
  });
});
