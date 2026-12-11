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
  await errorToast()
    .filter({ hasText: /Kunne ikke lagre/ })
    .waitFor();
  assert.equal(
    await page()
      .locator(".toast:not(.error-toast)")
      .filter({ hasText: /Lagret «/ })
      .count(),
    0,
  );
  assert.notEqual(await page().title(), "py – SkoleCAS");
  // Utkastet er ikke borte, og dokumentet har fortsatt ikke noe program.
  assert.match(await page().locator(".cm-line").first().innerText(), /^# x+/);
  assert.equal((await app.rpc("python_code")).text, "");
});

test("«Ny» venter også: dokumentet byttes ikke mens utkastet er avvist", async () => {
  await reject();
  await app.menu("Ny");
  await errorToast()
    .filter({ hasText: /Kunne ikke åpne/ })
    .waitFor();
  await rejected().waitFor();
  assert.match(await page().locator(".cm-line").first().innerText(), /^# x+/);
});

/** Skallet ber om lukking slik appen gjør når dokumentet i motoren er lagret og Python har vært i
 * bruk (se `on_close` i src-tauri/src/lib.rs). */
const closeVerified = () =>
  page().evaluate(() =>
    window.dispatchEvent(new CustomEvent("skolecas:close-requested", { detail: { verify: true } })),
  );
const askDialog = () => page().getByRole("dialog", { name: "Lagre endringene?" });

/** Kallene grensesnittet sender til `close_window` fra nå av. */
function closeCalls() {
  const calls = [];
  page().on("request", (request) => {
    const body = request.postData() ?? "";
    if (request.url().endsWith("/rpc") && body.includes('"close_window"')) calls.push(body);
  });
  return calls;
}

test("Python-panelet ber skallet sjekke grensesnittet før lukking", async () => {
  assert.equal(await app.rpc("test_close_check"), true);
});

test("lukking rett etter første tastetrykk: utkastet sendes først, og spørsmålet kommer", async () => {
  assert.equal((await app.rpc("document_state")).dirty, false);
  await page().locator(".cm-content").click();
  await page().keyboard.press("ControlOrMeta+End");
  // Ett tastetrykk, og lukking med en gang: panelet har ikke sendt det ennå (det venter 400 ms).
  await page().keyboard.type("#");
  await closeVerified();
  await askDialog().waitFor();
  assert.equal((await app.rpc("document_state")).dirty, true);
  assert.match((await app.rpc("python_code")).text, /#$/);
  await app.rpc("test_set_dialog_path", { name: "rask.skcas" });
  await askDialog().getByRole("button", { name: "Lagre …", exact: true }).click();
  await askDialog().waitFor({ state: "detached" });
  assert.equal((await app.rpc("document_state")).dirty, false);
});

test("lukking uten noe som venter: vinduet lukkes uten spørsmål", async () => {
  assert.equal((await app.rpc("document_state")).dirty, false);
  const calls = closeCalls();
  await closeVerified();
  await app.until(async () => calls.length > 0, "lukkingen");
  assert.match(calls[0], /"save":false/);
  assert.equal(await askDialog().count(), 0);
});

test("lukking: et avvist utkast regnes som ulagret, og «Lagre» lagrer ikke forrige versjon", async () => {
  await reject();
  await app.rpc("test_set_dialog_path", { name: "lukk.skcas" });
  await closeVerified();
  await askDialog().getByRole("button", { name: "Lagre …", exact: true }).click();
  await askDialog()
    .getByRole("alert")
    .filter({ hasText: /Kunne ikke lagre/ })
    .waitFor();
  assert.ok(await askDialog().isVisible());
  assert.notEqual(await page().title(), "lukk – SkoleCAS");
  assert.equal((await app.rpc("python_code")).text, "");
  await askDialog().getByRole("button", { name: "Avbryt" }).click();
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
  assert.equal((await app.rpc("python_code")).text, "print(42)");
});

test("ingen feil i konsollen", () => {
  // Avvisningen er en brukerfeil og logges med vilje; alt annet skal være rent.
  const unexpected = app.errors.filter(
    (e) => !/Python-fil|høyst|for stor|too large/i.test(String(e)),
  );
  assert.deepEqual(unexpected, []);
});
