// Deloppgavemerker i CAS (B9 fase 2, docs/besvarelse.md P3 og P6): `b)` alene på en rad er en
// overskrift uten svar, samme bokstav to ganger gir en melding, og Alt+D eller knappen over feltet
// legger til neste merke. Merkene følger angring og oppgavebytte.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("Deloppgavemerker i CAS", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const inputs = async () => (await t.casRows()).map((r) => r.input);
  const rowsAre = (wanted, what) =>
    t.until(async () => JSON.stringify(await inputs()) === JSON.stringify(wanted), what);
  const chip = () => t.page.locator(".cas-new-subtask");
  const chipSays = (letter) =>
    t.until(
      async () => (await chip().innerText()).startsWith(`Ny deloppgave ${letter})`),
      `knappen ${letter})`,
    );
  const composer = () => t.page.locator("#cas-ny");

  it("et merke er en overskrift uten svar, og samme bokstav to ganger gir en melding", async () => {
    await t.casTypeAll("a)", "1 + 1", "A)");
    const rows = await t.casRows();
    assert.deepEqual(
      rows.map((r) => [r.subtask ?? null, r.error ?? null]),
      [
        ["a", null],
        [null, null],
        ["a", null],
      ],
    );
    assert.equal(rows[1].output.text, "2", "radene mellom regnes som før");
    for (const row of [1, 3]) {
      await t.page
        .locator(".cas-row.cas-merke")
        .nth(row === 1 ? 0 : 1)
        .waitFor();
      assert.equal(await t.casEye(row).count(), 0, `rad ${row} har ikke øye`);
      assert.equal(await t.casLine(row).locator(".svar").count(), 0, `rad ${row} har ikke svar`);
    }
    // Radnummeret teller merkene med.
    assert.equal(await t.casLine(3).locator(".nr").innerText(), "3");
    assert.match(
      await t.casLine(3).locator(".cas-subtask-again").innerText(),
      /^a\) står allerede i rad 1\./,
    );
    assert.equal(await t.casLine(1).locator(".cas-subtask-again").count(), 0);
    if (process.env.SHOTS)
      await t.page.locator(".cas-panel").screenshot({ path: process.env.SHOTS });
  });

  it("Enter rett etter Alt+D legger raden under merket, ikke over det", async () => {
    await t.casType("x + 1");
    await composer().fill("x + 2");
    // Begge tastene sendes før motoren svarer på den første.
    await composer().evaluate((field) => {
      const key = (init) =>
        field.dispatchEvent(
          new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init }),
        );
      key({ key: "∂", code: "KeyD", altKey: true });
      key({ key: "Enter", code: "Enter" });
    });
    await rowsAre(["x + 1", "a)", "x + 2"], "merket og så raden");
    // To raske Alt+D gir to bokstaver.
    await composer().evaluate((field) => {
      for (let i = 0; i < 2; i++) {
        field.dispatchEvent(
          new KeyboardEvent("keydown", {
            key: "∂",
            code: "KeyD",
            altKey: true,
            bubbles: true,
            cancelable: true,
          }),
        );
      }
    });
    await rowsAre(["x + 1", "a)", "x + 2", "b)", "c)"], "b) og c)");
  });

  it("Alt+D og knappen legger til neste merke, også når det trykkes raskt", async () => {
    await t.casOpen();
    await chipSays("a");
    await t.casType("x + 1");
    // Et utkast i feltet nederst blir stående under merket.
    await composer().fill("2 + 2");
    await composer().press("Alt+KeyD");
    await rowsAre(["x + 1", "a)"], "merket a)");
    await chipSays("b");
    assert.equal(await composer().inputValue(), "2 + 2", "utkastet");
    assert.equal(
      await t.page.evaluate(() => document.activeElement?.id),
      "cas-ny",
      "markøren i feltet nederst",
    );
    // To raske trykk gir to bokstaver, ikke samme bokstav to ganger.
    await composer().press("Alt+KeyD");
    await composer().press("Alt+KeyD");
    await rowsAre(["x + 1", "a)", "b)", "c)"], "to merker til");
    // Knappen gjør det samme; ∂ skrives ikke i feltet.
    await chip().click();
    await rowsAre(["x + 1", "a)", "b)", "c)", "d)"], "merket fra knappen");
    assert.equal(await composer().inputValue(), "2 + 2");
    // Fra en lagret rad virker tasten også, og merket kommer nederst.
    await t.casField(1).press("Alt+KeyD");
    await rowsAre(["x + 1", "a)", "b)", "c)", "d)", "e)"], "merket fra rad 1");
  });

  it("feilen på utkastet i feltet nederst flytter ned med utkastet (review F4)", async () => {
    await t.casType("x + 1");
    const row = await t.casType("x +", { rejected: true });
    assert.equal(row, 2);
    await composer().press("Alt+KeyD");
    await rowsAre(["x + 1", "a)"], "merket");
    await t.until(async () => (await t.casError(3).count()) === 1, "feilen under feltet nederst");
    assert.equal(await t.casError(2).count(), 0, "ikke på overskriften");
    assert.equal(await composer().inputValue(), "x +");
  });

  it("utkastet i en tom logg står under merket etter angre og gjør om (review F6)", async () => {
    await t.casOpen();
    await composer().fill("2 + 2");
    await chip().click();
    await rowsAre(["a)"], "merket");
    assert.equal(await composer().inputValue(), "2 + 2");
    await t.page.evaluate(() => document.activeElement?.blur?.());
    await t.page.keyboard.press("Control+z");
    await rowsAre([], "angret");
    await t.until(
      async () => (await composer().inputValue()) === "2 + 2",
      "utkastet tilbake på rad 1",
    );
    await t.page.keyboard.press("Control+y");
    await rowsAre(["a)"], "gjort om");
    await t.until(async () => (await composer().inputValue()) === "2 + 2", "utkastet under merket");
    assert.equal(await t.casField(1).inputValue(), "a)", "merket står");
    await composer().press("Enter");
    await rowsAre(["a)", "2 + 2"], "raden under merket");
  });

  it("merkene følger angring, oppgavebytte og 3D", async () => {
    await t.casTypeAll("a)", "1 + 2");
    await chipSays("b");
    await t.page.evaluate(() => document.activeElement?.blur?.());
    await t.page.keyboard.press("Control+z");
    await t.page.keyboard.press("Control+z");
    await rowsAre([], "angret");
    await chipSays("a");
    await t.page.keyboard.press("Control+y");
    await rowsAre(["a)"], "gjort om");
    await chipSays("b");
    // En ny oppgave begynner på a), og den første har fortsatt sitt.
    await t.page.getByRole("button", { name: "Ny oppgave", exact: true }).click();
    const tabs = t.page.getByRole("tablist", { name: "Oppgave", exact: true });
    await t.until(async () => (await tabs.getByRole("tab").count()) === 2, "den nye oppgaven");
    await t.idle();
    await chipSays("a");
    await composer().press("Alt+KeyD");
    await rowsAre(["a)"], "a) i oppgave 2");
    await tabs.getByRole("tab", { name: "Oppgave 1", exact: true }).click();
    await t.idle();
    await chipSays("b");
    // Bokstavene i 3D teller med: neste i 2D kommer etter dem. (Raden i 3D skrives rett i motoren;
    // neste rad i 2D henter det nye bildet.)
    await t.rpc("cas_eval", { row: 1, text: "c)", mode: "exact", surface: "space" });
    await t.casType("1 + 1");
    await chipSays("d");
  });
});
