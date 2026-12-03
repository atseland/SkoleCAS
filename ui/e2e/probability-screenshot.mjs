// Skjermbilde av sannsynlighetspanelet, tatt i den hodeløse nettleseren.
// `node e2e/probability-screenshot.mjs [fil]` etter `pnpm build`.
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { start } from "./harness.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const target = process.argv[2] ?? resolve(here, "../../docs/screenshots/probability.png");

const t = await start();
try {
  await t.reset();
  await t.rpc("probability_save", {
    settings: {
      distribution: "binomial",
      params: { binomial: { n: "30", p: "0.4" } },
      mode: "between",
      a: "9",
      b: "15",
      normalApproximation: true,
    },
  });
  await t.page.reload();
  await t.app("Sannsynlighet");
  await t.page.locator(".probability-value output").waitFor();
  await t.page.mouse.move(0, 0);
  await t.page.waitForTimeout(500);
  await t.page.screenshot({ path: target });
  console.log(target);
  if (t.errors.length) console.error(t.errors);
} finally {
  await t.stop();
}
