// Alle nettlesertestene i WebKit, den nærmeste stedfortrederen for WKWebView, som appen bruker på
// macOS. Nettleseren installeres én gang med `pnpm exec playwright-core install webkit`.
//
// pnpm -C ui e2e:webkit
import { readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { run } from "node:test";
import { spec } from "node:test/reporters";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
/** Lengste tid for én testfil. */
const FILE_TIMEOUT = 1_800_000;
// Testfilene kjøres i egne prosesser og arver miljøet.
process.env.E2E_BROWSER = "webkit";

const files = readdirSync(here)
  .filter((name) => name.endsWith(".test.mjs"))
  .sort()
  .map((name) => join(here, name));

const tests = run({ files, concurrency: false, timeout: FILE_TIMEOUT });
tests.on("test:fail", () => (process.exitCode = 1));
tests.compose(spec).pipe(process.stdout);
