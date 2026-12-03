// Skjermbilde av 3D-delappen, tatt i den hodeløse nettleseren.
// `node e2e/space-screenshot.mjs [fil] [light|dark]` etter `pnpm build`.
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { GL, start } from "./harness.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const target = process.argv[2] ?? resolve(here, "../../docs/screenshots/3d.png");

const t = await start({ args: GL });
try {
  await t.reset();
  await t.page.emulateMedia({ colorScheme: process.argv[3] ?? "light" });
  await t.app("3D");
  for (const text of [
    "z = (x^2 - y^2) / 8 - 2",
    "M = (-2, 2, 2)",
    "k = Kule(M, 1.5)",
    "A = (1, -3, 0)",
    "B = (3, -3, 0)",
    "K = Kube(A, B)",
    "C = (4, 0, 0)",
    "D = (0, 4, 0)",
    "E = (0, 0, 2)",
    "p = Plan(C, D, E)",
    "V = Volum(K)",
  ]) {
    await t.type(text);
  }
  const close = t.page.getByRole("button", { name: "Lukk tastaturet" });
  if (await close.isVisible()) await close.click();
  await t.page.locator('.space[data-quality="fine"][data-meshes="4"]').waitFor();
  await t.page.mouse.move(0, 0);
  await t.page.waitForTimeout(800);
  await t.page.screenshot({ path: target });
  console.log(target);
  if (t.errors.length) console.error(t.errors);
} finally {
  await t.stop();
}
