// Kjører nettlesertestene mange ganger på rad, med bremset prosessor i siden og annen last på
// maskinen, og teller hvilke tester som svikter.
//
// pnpm -C ui e2e:stress [--file cas] [--runs 20] [--throttle 4] [--load 4]
//
// --file      bare denne testfilen (`cas` eller `cas.test.mjs`); kan gjentas. Uten den kjøres alle
//             filene, og det krever brukerens ja (se .claude/hooks/agent-guard.sh).
// --runs      antall gjennomkjøringer
// --throttle  hvor mange ganger siden bremses (1 slår det av)
// --load      antall prosesser som holder hver sin kjerne opptatt mens testene går
import { spawn } from "node:child_process";
import { copyFileSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, relative } from "node:path";
import { run } from "node:test";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { buildServer } from "./harness.mjs";

const here = dirname(fileURLToPath(import.meta.url));
/** Lengste tid for én testfil; universell utforming bruker flere minutter på en bremset side. */
const FILE_TIMEOUT = 1_800_000;

const { values } = parseArgs({
  // pnpm sender med et eventuelt «--» foran argumentene.
  args: process.argv.slice(2).filter((a) => a !== "--"),
  options: {
    runs: { type: "string", default: "20" },
    throttle: { type: "string", default: "4" },
    load: { type: "string", default: "4" },
    file: { type: "string", multiple: true, default: [] },
  },
});
const [runs, throttle, load] = [values.runs, values.throttle, values.load].map(Number);
if (![runs, throttle, load].every(Number.isInteger) || runs < 1 || throttle < 1 || load < 0) {
  throw new Error("--runs, --throttle og --load må være hele tall");
}

const all = readdirSync(here)
  .filter((name) => name.endsWith(".test.mjs"))
  .sort();
const wanted = values.file.map((name) => (name.endsWith(".test.mjs") ? name : `${name}.test.mjs`));
const unknown = wanted.filter((name) => !all.includes(name));
if (unknown.length) throw new Error(`fant ikke ${unknown.join(", ")} i ui/e2e/`);
const files = (wanted.length ? all.filter((name) => wanted.includes(name)) : all).map((name) =>
  join(here, name),
);

const logs = mkdtempSync(join(tmpdir(), "skolecas-stress-"));
// Testserveren bygges én gang og kopieres unna, så andre cargo-bygg i samme mappe kan gå mens
// testene gjør det. Testfilene arver miljøet.
const built = buildServer();
process.env.E2E_SERVER_BIN = join(logs, basename(built));
copyFileSync(built, process.env.E2E_SERVER_BIN);
process.env.E2E_CPU_THROTTLE = String(throttle);
// Bremsingen finnes bare i Chromium.
process.env.E2E_BROWSER = "chromium";

// En løkke uten pauser. Den gir seg selv om denne prosessen blir drept uten å rydde opp.
const BUSY = `for (;;) {
  for (let i = 0; i < 1e8; i++);
  if (process.ppid !== ${process.pid}) break;
}`;
const burners = Array.from({ length: load }, () =>
  spawn(process.execPath, ["-e", BUSY], { stdio: "ignore" }),
);
const quiet = () => burners.forEach((b) => b.kill("SIGKILL"));
const flakes = new Map();
// Kopien av serveren fjernes alltid; mappen blir bare liggende når den har feilmeldinger.
process.on("exit", () => {
  quiet();
  rmSync(flakes.size ? process.env.E2E_SERVER_BIN : logs, { recursive: true, force: true });
});
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => process.exit(130));

async function once() {
  let passed = 0;
  const failed = [];
  for await (const { type, data } of run({ files, concurrency: false, timeout: FILE_TIMEOUT })) {
    if (type !== "test:pass" && type !== "test:fail") continue;
    const suite = data.details?.type === "suite";
    if (type === "test:pass") {
      if (!suite) passed++;
      continue;
    }
    const error = data.details?.error;
    // En samling som bare svikter fordi en test i den gjorde det, telles ikke for seg.
    if (error?.failureType === "subtestsFailed") continue;
    failed.push({
      test: `${relative(here, data.file ?? "")}: ${data.name}`,
      error: String(error?.cause?.stack ?? error?.cause ?? error),
    });
  }
  return { passed, failed };
}

let clean = 0;
console.log(`${runs} kjøringer, ${throttle}× bremset side, ${load} lastprosesser`);
try {
  for (let i = 1; i <= runs; i++) {
    const started = Date.now();
    const { passed, failed } = await once();
    // Ingen kjørte tester er ikke en bestått kjøring.
    const ok = failed.length === 0 && passed > 0;
    if (ok) clean++;
    const seconds = ((Date.now() - started) / 1000).toFixed(0);
    console.log(`kjøring ${i}: ${passed} besto, ${failed.length} sviktet (${seconds} s)`);
    for (const { test, error } of failed) {
      console.log(`  ${test}\n    ${error.split("\n")[0]}`);
      flakes.set(test, (flakes.get(test) ?? 0) + 1);
    }
    if (failed.length) {
      const text = failed.map((f) => `${f.test}\n${f.error}\n`).join("\n");
      writeFileSync(join(logs, `kjoring-${i}.log`), text);
    }
  }
} finally {
  quiet();
}

console.log(`\n${clean} av ${runs} kjøringer uten feil`);
for (const [test, count] of [...flakes].sort((a, b) => b[1] - a[1])) {
  console.log(`  ${count}/${runs}  ${test}`);
}
if (flakes.size) console.log(`Feilmeldingene ligger i ${logs}`);
process.exit(clean === runs ? 0 : 1);
