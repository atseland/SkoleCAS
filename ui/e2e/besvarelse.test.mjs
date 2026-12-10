// Besvarelsespanelet (B9 fase 3, docs/besvarelse.md U2, P4, P5, K8, K9): svaret skrives gjennom
// panelet og overlever oppgavebytte uten at feltet forlates, et slettet merke gir «Svar uten
// deloppgave», ●/○ kan angres, og figuren kan justeres.
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("Besvarelsen", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const panel = () => t.page.locator(".answer-panel");
  const openPanel = async () => {
    await t.page.getByRole("button", { name: "Besvarelse", exact: true }).click();
    await panel().waitFor();
    await t.idle();
  };
  const field = (letter) => panel().getByRole("textbox", { name: `Svar på ${letter})`, exact: true });
  const tabs = () => t.page.getByRole("tablist", { name: "Oppgave", exact: true });
  const tab = (name) => tabs().getByRole("tab", { name, exact: true });
  const dots = (name) => tab(name).locator(".task-missing").count();

  it("feltet står og beholder fokus mens svaret sendes", async () => {
    await t.casTypeAll("a)", "2 + 3");
    await openPanel();
    await field("a").click();
    await t.page.keyboard.type("Summen");
    // Lenger enn pausen før sending; panelet henter besvarelsen på nytt etterpå.
    await t.until(async () => (await t.rpc("answer_view")).sections[0]?.answer === "Summen", "sendt");
    await t.idle();
    await t.page.keyboard.type(" er 5.");
    assert.equal(await field("a").inputValue(), "Summen er 5.");
    assert.equal(
      await t.page.evaluate(() => document.activeElement?.getAttribute("aria-label")),
      "Svar på a)",
      "markøren er i feltet",
    );
  });

  it("svaret som ikke er sendt ennå, kommer med når dokumentet lagres", async () => {
    await t.casTypeAll("a)", "2 + 3");
    await openPanel();
    await t.rpc("test_set_dialog_path", { name: "svar.skcas" });
    await field("a").click();
    await t.page.keyboard.type("Lagret svar");
    // Rett til lagring fra feltet, før svaret er sendt av seg selv.
    await t.page.keyboard.press("Control+s");
    await t.until(async () => existsSync(join(t.work, "svar.skcas")), "fila");
    await t.until(async () => !(await t.rpc("document_state")).dirty, "lagret");
    assert.equal((await t.rpc("answer_view")).sections[0].answer, "Lagret svar", "svaret er i dokumentet som ble lagret");
  });

  it("panelet står i alle arbeidsområdene", async () => {
    await t.casTypeAll("a)", "1 + 1");
    await openPanel();
    for (const name of ["3D", "Regneark", "Python", "Sannsynlighet", "Kalkulator", "2D"]) {
      await t.app(name);
      await t.idle();
      assert.ok(await panel().isVisible(), `panelet i ${name}`);
      assert.ok(await field("a").isVisible(), `svarfeltet i ${name}`);
    }
    // Lukkes det, er det lukket overalt.
    await t.page.getByRole("button", { name: "Besvarelse", exact: true }).click();
    await t.until(async () => (await panel().count()) === 0, "panelet lukket");
  });

  it("svaret står der etter oppgavebytte, også når feltet ikke ble forlatt", async () => {
    await t.casTypeAll("a)", "2 + 3");
    await openPanel();
    await t.until(async () => (await dots("Oppgave 1")) === 1, "prikken på fanen");
    assert.match(await panel().locator(".answer-status").innerText(), /Mangler svar: a\)/);
    await field("a").click();
    await t.page.keyboard.type("Summen er 5.");
    // Rett til en ny oppgave, før svaret er sendt av seg selv.
    await t.page.getByRole("button", { name: "Ny oppgave", exact: true }).click();
    await t.until(async () => (await tabs().getByRole("tab").count()) === 2, "den nye oppgaven");
    await t.idle();
    assert.equal(await panel().locator(".answer-section").count(), 0, "den nye oppgaven er tom");
    await tab("Oppgave 1").click();
    await t.idle();
    await t.until(async () => (await field("a").inputValue()) === "Summen er 5.", "svaret tilbake");
    assert.equal(await dots("Oppgave 1"), 0, "ingen prikk når svaret står");
    const view = await t.rpc("answer_view");
    assert.equal(view.sections[0].answer, "Summen er 5.");
  });

  it("et slettet merke gir «Svar uten deloppgave», som kan slettes og angres", async () => {
    await t.casTypeAll("a)", "1 + 1");
    await openPanel();
    await field("a").fill("To.");
    await t.idle();
    await t.until(async () => (await t.rpc("answer_view")).sections[0]?.answer === "To.", "svaret i motoren");
    // Merket slettes i motoren; neste rad henter det nye bildet.
    await t.rpc("cas_delete", { row: 1 });
    await t.casType("2 + 2");
    const orphan = panel().locator(".answer-orphan");
    await orphan.waitFor();
    assert.match(await orphan.innerText(), /Svar uten deloppgave \(a\): «To\.»/);
    await orphan.getByRole("button", { name: "Slett", exact: true }).click();
    await t.until(async () => (await orphan.count()) === 0, "svaret er slettet");
    await t.page.locator(".toast-action", { hasText: "Angre" }).click();
    await t.idle();
    await t.until(async () => (await t.rpc("answer_view")).orphans.length === 1, "svaret tilbake i motoren");
    await orphan.waitFor();
  });

  it("●/○ endres med ett klikk og kan angres", async () => {
    await t.casTypeAll("1 + 1", "1/0");
    await openPanel();
    const toggles = panel().locator(".answer-toggle");
    const pressed = async () => Promise.all([0, 1].map((i) => toggles.nth(i).getAttribute("aria-pressed")));
    const pressedAre = (wanted, what) =>
      t.until(async () => JSON.stringify(await pressed()) === JSON.stringify(wanted), what);
    // Regelen: rader med feil er ute, resten inne.
    await pressedAre(["true", "false"], "regelen");
    await toggles.nth(0).click();
    await pressedAre(["false", "false"], "rad 1 ute");
    await t.page.evaluate(() => document.activeElement?.blur?.());
    await t.page.keyboard.press("Control+z");
    await pressedAre(["true", "false"], "angret");
    await t.page.keyboard.press("Control+y");
    await pressedAre(["false", "false"], "gjort om");
  });

  it("figuren vises for deloppgaven, og utsnittet kan justeres og lagres", async () => {
    await t.casTypeAll("a)", "A := (1, 2)", "b)", "3 + 4");
    await openPanel();
    const figures = panel().locator(".answer-figure");
    await t.until(async () => (await figures.locator("img").count()) === 1, "én figur, til a)");
    await figures.getByRole("button", { name: "Juster", exact: true }).click();
    const dialog = t.page.getByRole("dialog", { name: "Juster figuren til a)" });
    await dialog.waitFor();
    await dialog.locator(".answer-adjust-view img").waitFor();
    await dialog.getByRole("button", { name: "Zoom ut", exact: true }).click();
    await t.idle();
    await dialog.getByRole("button", { name: "Ferdig", exact: true }).click();
    await t.idle();
    const figure = await t.rpc("answer_figure", { letter: "a", widthPx: 132, heightPx: 104 });
    assert.equal(figure.adjusted, true, "utsnittet er lagret");
  });
});
