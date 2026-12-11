// Pakkene lastes i bakgrunnen når Python er klar; en kjøring som trenger en pakke som ikke er
// lastet ennå, venter synlig på den, og Stopp virker under ventingen.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { start } from "./python-harness.mjs";

let app;
before(async () => (app = await start()));
after(() => app?.stop());

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const packages = async () => ((await app.panel().getAttribute("data-packages")) ?? "").split(",");
const status = () => app.page.locator(".python-phase-text");

/** Siden på nytt, med scipy-hjulet bremset så ventingen er lett å treffe. */
async function slowScipy() {
  await app.page.route("**/scipy-*.whl", async (route) => {
    await sleep(3000);
    await route.continue();
  });
  await app.page.reload();
  await app.idle();
  await app.app("Python");
  await app.ready();
}

test("numpy, matplotlib og scipy lastes i bakgrunnen uten at noen trykker Kjør", async () => {
  await app.page.waitForFunction(
    () =>
      ["numpy", "matplotlib", "scipy"].every((p) =>
        document.querySelector(".python-panel")?.dataset.packages?.split(",").includes(p),
      ),
    null,
    { timeout: 120_000 },
  );
  assert.equal(app.errors.length, 0);
});

test("Kjør før pakken er lastet viser «Laster scipy …» og gir så riktig resultat", async () => {
  await slowScipy();
  await app.setCode(
    "from scipy.stats import linregress\nprint(round(linregress([1, 2, 3], [2, 4, 6]).slope, 3))",
  );
  await app.run();
  await status()
    .filter({ hasText: /Laster .*scipy/ })
    .waitFor({ timeout: 10_000 });
  await app.finished();
  assert.match(await app.output().innerText(), /2\.0/);
  assert.ok((await packages()).includes("scipy"));
  assert.doesNotMatch(await status().innerText(), /Laster/);
});

test("Stopp mens kjøringen venter på en pakke", async () => {
  await slowScipy();
  await app.setCode('import scipy\nprint("skal ikke vises")');
  await app.run();
  await status()
    .filter({ hasText: /Laster .*scipy/ })
    .waitFor({ timeout: 10_000 });
  const before = Date.now();
  await app.page.getByRole("button", { name: "Stopp", exact: true }).click();
  await app.finished();
  assert.ok(Date.now() - before < 2000, "Stopp svarer med en gang");
  assert.match(await app.output().innerText(), /Stoppet/);
  // Koden kjøres ikke når pakken er ferdig, og en ny kjøring virker.
  await sleep(4000);
  assert.doesNotMatch(await app.output().innerText(), /skal ikke vises/);
  await app.setCode("import scipy\nprint('ok')");
  await app.run();
  await app.finished();
  assert.match(await app.output().innerText(), /^ok/m);
});
