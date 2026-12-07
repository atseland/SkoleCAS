// Avvist lagring av Python-filene: utkastet blir stående, feilen vises, og dokumentet verken
// lagres (ingen kvittering) eller byttes før eleven har rettet det.
import assert from "node:assert/strict";
import { after, before, beforeEach, test } from "node:test";
import { start } from "./python-harness.mjs";

let app;
before(async () => (app = await start()));
after(() => app?.stop());
beforeEach(() => app.fresh());

const page = () => app.page;
const rejected = () => page().locator(".python-panel[data-rejected]");
const errorToast = () => page().locator(".error-toast");
/** Over 1 MiB: Rust avviser en fil som er større. */
const TOO_BIG = `${"# ".padEnd(100, "x")}\n`.repeat(11_000);

async function reject() {
  await app.setCode(TOO_BIG);
  await rejected().waitFor({ timeout: 20_000 });
}

test("en for stor fil: Lagre viser feilen, gir ingen kvittering og beholder utkastet", async () => {
  await reject();
  assert.match(await page().locator(".python-file-state").innerText(), /Ikke lagret/);
  await app.rpc("test_set_dialog_path", { name: "py.skcas" });
  await page().keyboard.press("Control+s");
  await errorToast().filter({ hasText: /Kunne ikke lagre/ }).waitFor();
  assert.equal(await page().locator(".toast:not(.error-toast)").filter({ hasText: /Lagret «/ }).count(), 0);
  assert.notEqual(await page().title(), "py – SkoleCAS");
  // Utkastet er ikke borte, og dokumentet har fortsatt ikke noe program.
  assert.match(await page().locator(".cm-line").first().innerText(), /^# x+/);
  assert.equal((await app.rpc("python_files")).files.length, 0);
});

test("«Ny» venter også: dokumentet byttes ikke mens utkastet er avvist", async () => {
  await reject();
  await app.menu("Ny");
  await errorToast().filter({ hasText: /Kunne ikke åpne/ }).waitFor();
  await rejected().waitFor();
  assert.match(await page().locator(".cm-line").first().innerText(), /^# x+/);
});

test("lukking: et avvist utkast regnes som ulagret, og «Lagre» lagrer ikke forrige versjon", async () => {
  await reject();
  // Skallet får vite det, så lukking spør selv om dokumentet i motoren er lagret.
  assert.equal(await app.rpc("test_unsent"), true);
  await app.rpc("test_set_dialog_path", { name: "lukk.skcas" });
  const ask = page().getByRole("dialog", { name: "Ulagrede endringer" });
  await page().evaluate(() => window.dispatchEvent(new CustomEvent("skolecas:close-requested")));
  await ask.getByRole("button", { name: "Lagre", exact: true }).click();
  await ask.getByRole("alert").filter({ hasText: /Kunne ikke lagre/ }).waitFor();
  assert.ok(await ask.isVisible());
  assert.notEqual(await page().title(), "lukk – SkoleCAS");
  assert.equal((await app.rpc("python_files")).files.length, 0);
  await ask.getByRole("button", { name: "Avbryt" }).click();
  // Rettet opp: ikke lenger noe skallet mangler.
  await app.setCode("print(1)");
  await app.until(async () => (await app.rpc("test_unsent")) === false, "meldingen til skallet");
});

test("når eleven retter opp, lagres det som vanlig", async () => {
  await reject();
  await app.setCode("print(42)");
  await page().locator(".python-panel:not([data-rejected])").waitFor({ timeout: 20_000 });
  assert.match(await page().locator(".python-file-state").innerText(), /Sikkerhetskopiert|Lagret/);
  assert.equal(await errorToast().count(), 0);
  await app.rpc("test_set_dialog_path", { name: "py.skcas" });
  await page().keyboard.press("Control+s");
  await app.until(async () => (await page().title()) === "py – SkoleCAS", "lagringen");
  assert.equal((await app.rpc("python_files")).files[0].text, "print(42)");
});

test("ingen feil i konsollen", () => {
  // Avvisningen er en brukerfeil og logges med vilje; alt annet skal være rent.
  const unexpected = app.errors.filter((e) => !/Python-fil|høyst|for stor|too large/i.test(String(e)));
  assert.deepEqual(unexpected, []);
});
