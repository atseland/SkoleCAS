// Skjermbilde til dokumentasjonen: en geometrikonstruksjon og en funksjonsgraf, bygget i den
// hodeløse nettleseren. `node e2e/screenshot.mjs [fil]` etter `pnpm build`.
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { start } from "./harness.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const target = process.argv[2] ?? resolve(here, "../../docs/screenshots/app-final.png");

const t = await start();
try {
  await t.reset();
  await t.show("Verktøy");
  await t.tool("Mangekant");
  for (const [x, y] of [
    [-5, -2],
    [-1, -2],
    [-4, 2],
    [-5, -2],
  ])
    await t.click(x, y);
  await t.until(async () => (await t.objects()).length === 7, "trekanten");
  await t.tool("Sirkel gjennom tre punkter");
  for (const [x, y] of [
    [-5, -2],
    [-1, -2],
    [-4, 2],
  ])
    await t.click(x, y);
  await t.tool("Midtpunkt");
  const circle = (
    await t.until(async () => (await t.objects()).find((o) => o.kind === "circle"), "sirkelen")
  ).name;
  await t.show("CAS");
  await t.type(`M = Sentrum(${circle})`);
  await t.type("α = Vinkel(B, A, C)");
  await t.typeWithSliders("f(x) = k (x - 3)^2 - 2");
  await t.page.getByRole("slider", { name: "Glider k" }).fill("0.8");
  for (const suggestion of ["Nullpunkter", "Topp- og bunnpunkt"]) {
    await t.analyse("f", suggestion);
    await t.page.waitForTimeout(200);
  }
  // Raden til f er valgt, så «Neste steg» står under den.
  await (await t.casRowFor("f(x) = k (x - 3)^2 - 2")).scrollIntoViewIfNeeded();
  await t.page.mouse.move(0, 0);
  await t.page.waitForTimeout(500);
  await t.page.screenshot({ path: target });
  console.log(target);
  if (t.errors.length) console.error(t.errors);
} finally {
  await t.stop();
}
