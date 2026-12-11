// Ett Python-program per oppgave: ingen filfaner. Et .py-program kan åpnes (erstatter innholdet) og
// eksporteres, filer programmet skriver kan lastes ned, og programmet følger med .skcas-fila.
import assert from "node:assert/strict";
import { after, before, beforeEach, test } from "node:test";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { start } from "./python-harness.mjs";

let app;
before(async () => (app = await start()));
after(() => app?.stop());

const page = () => app.page;
const button = (name) => page().getByRole("button", { name, exact: true });
const programMenu = () => button("Program: åpne, eksporter og del");
const code = async () => (await app.rpc("python_code")).text;

// Hver test starter med tom kode, som i et nytt dokument.
beforeEach(() => app.fresh());

test("Python-panelet har ingen filfaner og ingen «Ny fil»", async () => {
  assert.equal(await page().locator(".python-head").getByRole("tab").count(), 0);
  assert.equal(await button("Ny fil").count(), 0);
  assert.equal(await page().locator(".python-program-name").innerText(), "main.py");
});

test("filer programmet skriver, kan lastes ned", async () => {
  await app.setCode(
    [
      'with open("resultat.txt", "w") as f:',
      '    f.write("svaret er 42\\n")',
      "import matplotlib.pyplot as plt",
      "plt.plot([1, 2], [1, 2])",
      'plt.savefig("graf.png")',
    ].join("\n"),
  );
  await app.run();
  await app.finished();
  const text = await app.output().innerText();
  assert.match(text, /Programmet lagde graf\.png\./);
  assert.match(text, /Programmet lagde resultat\.txt\./);
  // «Last ned» går gjennom Rust og systemets lagredialog (her: arbeidsmappen).
  const png = await app.written("graf.png", () => button("Last ned graf.png").click());
  assert.equal(png.subarray(1, 4).toString(), "PNG");
  const txt = await app.written("resultat.txt", () => button("Last ned resultat.txt").click());
  assert.equal(txt.toString("utf8"), "svaret er 42\n");
});

test("Program-menyen: åpne et program (.py) erstatter innholdet", async () => {
  await app.setCode('print("gammelt")');
  await app.until(async () => (await code()) === 'print("gammelt")', "det gamle programmet");
  writeFileSync(join(app.work, "eget.py"), 'print("fra fil")\n');
  await app.rpc("test_set_dialog_path", { name: "eget.py" });
  await programMenu().click();
  await page().getByRole("menuitem", { name: "Åpne .py …" }).click();
  await page().locator(".cm-content").getByText('print("fra fil")').waitFor();
  assert.equal(await page().locator(".cm-content").getByText("gammelt").count(), 0);
  await app.until(async () => (await code()) === 'print("fra fil")\n', "programmet i dokumentet");
  await app.run();
  await app.finished();
  assert.match(await app.output().innerText(), /fra fil/);
});

test("Program-menyen: eksporter som .py gjennom filvelgeren", async () => {
  await app.setCode('print("eksport")');
  const bytes = await app.written("min.py", async () => {
    await programMenu().click();
    await page().getByRole("menuitem", { name: "Eksporter som .py …" }).click();
  });
  assert.equal(bytes.toString("utf8"), 'print("eksport")');
});

test("en fil som ikke er tekst, gir en melding fra Rust og endrer ikke programmet", async () => {
  writeFileSync(join(app.work, "binær.py"), Buffer.from([0xff, 0xfe, 0x00, 0xc3]));
  await app.rpc("test_set_dialog_path", { name: "binær.py" });
  await programMenu().click();
  await page().getByRole("menuitem", { name: "Åpne .py …" }).click();
  await app
    .alerted()
    .filter({ hasText: /binær\.py/ })
    .waitFor();
  assert.equal(await code(), "");
});

test("programmet lagres i dokumentet og følger med en .skcas-fil", async () => {
  await app.setCode("print(42)");
  // Lagre venter på det eleven nettopp har skrevet (ingen venting på tidtakeren i panelet).
  await app.rpc("test_set_dialog_path", { name: "py.skcas" });
  await page().keyboard.press("Control+s");
  await app.until(async () => (await page().title()) === "py – SkoleCAS", "lagringen");
  await app.menu("Ny");
  await app.until(async () => (await code()) === "", "tomt dokument");
  // «Ny» gir CAS; Python-delappen er tom.
  await app.app("Python");
  await app.ready();
  await page().keyboard.press("Control+o");
  await app.until(async () => (await code()) === "print(42)", "åpningen");
  await app.ready();
  await page().locator(".cm-content").waitFor();
  assert.equal((await page().locator(".cm-line").first().innerText()).trim(), "print(42)");
});

test("ingen feil i konsollen", () => {
  assert.deepEqual(app.errors, []);
});
