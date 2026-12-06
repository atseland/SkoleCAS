// Én av flere like store biter av e2e-testene, til CI. `node e2e/shard.mjs <nr> <antall>`;
// `--list` viser bare fordelingen.
//
// Filene fordeles etter omtrentlig kjøretid (størst først, hver til den letteste biten), så én tung
// fil ikke gjør én bit mye tregere enn de andre. Alle `*.test.mjs` kjøres i nøyaktig én bit; en fil
// som ikke står i tabellen, regnes som middels tung. Tallene er sekunder i Chromium på en M-Mac
// (2026-12-06) og trenger bare å stemme omtrent.
import { readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { run } from "node:test";
import { spec } from "node:test/reporters";
import { fileURLToPath } from "node:url";

const SECONDS = {
  "a11y.test.mjs": 177,
  "layout-ux.test.mjs": 88,
  "space.test.mjs": 77,
  "document-state.test.mjs": 68,
  "sheet.test.mjs": 59,
  "app.test.mjs": 47,
  "geometry-dynamics.test.mjs": 46,
  "conics.test.mjs": 46,
  "lists-vectors.test.mjs": 44,
  "settings.test.mjs": 41,
  "pupil-ux.test.mjs": 41,
  "cas.test.mjs": 39,
  "custom-tools.test.mjs": 36,
  "numbers.test.mjs": 26,
  "autocomplete.test.mjs": 24,
  "input-language.test.mjs": 20,
  "ytelse.test.mjs": 18,
  "probability.test.mjs": 17,
  "error-language.test.mjs": 11,
  "language.test.mjs": 10,
  "ode.test.mjs": 10,
  "graph-search.test.mjs": 9,
  "shell.test.mjs": 7,
  "files.test.mjs": 5,
  "touch.test.mjs": 4,
  "i18n-text.test.mjs": 1,
  "queue.test.mjs": 1,
  "shared-ui.test.mjs": 1,
};
/** Antatt tid for en fil som ikke står over. */
const UNKNOWN = 30;
/** Oppstart av server og nettleser for hver fil. */
const STARTUP = 3;

const list = process.argv.includes("--list");
const [index, count] = process.argv.slice(2).filter((a) => a !== "--list").map(Number);
if (!(count >= 1 && index >= 1 && index <= count)) {
  console.error("bruk: node e2e/shard.mjs <nr> <antall>, f.eks. 2 3");
  process.exit(2);
}

const here = dirname(fileURLToPath(import.meta.url));
const files = readdirSync(here)
  .filter((name) => name.endsWith(".test.mjs"))
  .map((name) => ({ name, seconds: (SECONDS[name] ?? UNKNOWN) + STARTUP }))
  .sort((a, b) => b.seconds - a.seconds || a.name.localeCompare(b.name));

const shards = Array.from({ length: count }, () => ({ seconds: 0, files: [] }));
for (const file of files) {
  const lightest = shards.reduce((a, b) => (b.seconds < a.seconds ? b : a));
  lightest.seconds += file.seconds;
  lightest.files.push(file.name);
}

const mine = shards[index - 1];
console.log(`bit ${index}/${count}, ca. ${mine.seconds} s: ${mine.files.join(", ")}`);
if (list) process.exit(0);
const tests = run({
  files: mine.files.sort().map((name) => join(here, name)),
  concurrency: false,
  timeout: 1_800_000,
});
tests.on("test:fail", () => (process.exitCode = 1));
tests.compose(spec).pipe(process.stdout);
