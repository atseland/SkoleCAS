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
  const field = (letter) =>
    panel().getByRole("textbox", { name: `Svar på ${letter})`, exact: true });
  const tabs = () => t.page.getByRole("tablist", { name: "Oppgave", exact: true });
  const tab = (name) => tabs().getByRole("tab", { name, exact: true });
  const dots = (name) => tab(name).locator(".task-missing").count();
  const focused = () =>
    t.page.evaluate(() => document.activeElement?.getAttribute("aria-label") ?? null);

  /**
   * Hold igjen svarene til motoren (`answer_set`) til `release` kalles. `arrived` venter på det
   * første. Mens et kall holdes, blir grensesnittet ikke ledig.
   */
  async function holdAnswers() {
    let release;
    let found;
    const gate = new Promise((done) => (release = done));
    const first = new Promise((done) => (found = done));
    await t.page.route("**/rpc", async (route) => {
      if (JSON.parse(route.request().postData()).command === "answer_set") {
        found();
        await gate;
      }
      await route.continue();
    });
    const arrived = () =>
      Promise.race([
        first,
        new Promise((_, failed) =>
          setTimeout(() => failed(new Error("svaret kom aldri")), 30_000).unref(),
        ),
      ]);
    return { release, arrived };
  }

  it("feltet står og beholder fokus mens svaret sendes", async () => {
    await t.casTypeAll("a)", "2 + 3");
    await openPanel();
    await field("a").click();
    await t.page.keyboard.type("Summen");
    // Lenger enn pausen før sending; panelet henter besvarelsen på nytt etterpå.
    await t.until(
      async () => (await t.rpc("answer_view")).sections[0]?.answer === "Summen",
      "sendt",
    );
    await t.idle();
    await t.page.keyboard.type(" er 5.");
    assert.equal(await field("a").inputValue(), "Summen er 5.");
    assert.equal(
      await t.page.evaluate(() => document.activeElement?.getAttribute("aria-label")),
      "Svar på a)",
      "markøren er i feltet",
    );
  });

  // E26: feilen under feltet er motorens melding på norsk, aldri «[object Object]».
  const answerError = () => panel().locator(".answer-error");

  it("et svar motoren avviser, får motorens melding under feltet", async () => {
    await t.casTypeAll("a)", "2 + 3");
    await openPanel();
    await field("a").fill("x".repeat(20_001));
    await answerError().waitFor();
    assert.match(await answerError().innerText(), /^Svaret er for langt, høyst 20\D?000 tegn$/);
    // Rettet svar sendes og fjerner meldingen; ellers venter et utkast som stopper neste test.
    await field("a").fill("Kort");
    await t.until(async () => (await t.rpc("answer_view")).sections[0]?.answer === "Kort", "sendt");
    await answerError().waitFor({ state: "detached" });
  });

  it("en avvisning uten kjent form gir den generelle meldingen, ikke «[object Object]»", async () => {
    await t.casTypeAll("a)", "2 + 3");
    await openPanel();
    await t.page.route("**/rpc", async (route) => {
      if (JSON.parse(route.request().postData()).command !== "answer_set") return route.fallback();
      await route.fulfill({ json: { error: { reason: "ukjent" } } });
    });
    try {
      await field("a").fill("Svar");
      await answerError().waitFor();
      const text = await answerError().innerText();
      assert.doesNotMatch(text, /object/);
      assert.match(text, /^Noe gikk galt i SkoleCAS/);
    } finally {
      await t.page.unrouteAll({ behavior: "wait" });
    }
    await field("a").fill("Svar.");
    await t.until(
      async () => (await t.rpc("answer_view")).sections[0]?.answer === "Svar.",
      "sendt",
    );
    await answerError().waitFor({ state: "detached" });
  });

  it("svaret som ikke er sendt ennå, kommer med i fila som lagres", async () => {
    await t.casTypeAll("a)", "2 + 3");
    await openPanel();
    await t.rpc("test_set_dialog_path", { name: "svar.skcas" });
    const held = await holdAnswers();
    await field("a").click();
    await t.page.keyboard.type("Lagret svar");
    // Rett til lagring fra feltet; svaret er ennå ikke hos motoren.
    await t.page.keyboard.press("Control+s");
    await held.arrived();
    assert.equal(existsSync(join(t.work, "svar.skcas")), false, "lagringen venter på svaret");
    held.release();
    await t.until(async () => existsSync(join(t.work, "svar.skcas")), "fila");
    await t.until(async () => !(await t.rpc("document_state")).dirty, "lagret");
    // Fila åpnes i et nytt dokument; svaret i feltet kommer derfra, ikke fra økta.
    await t.page.unrouteAll({ behavior: "ignoreErrors" });
    await t.rpc("new_document");
    await t.reload();
    await t.page.keyboard.press("Control+o");
    await t.until(async () => (await t.rpc("answer_view")).sections.length === 1, "fila er åpnet");
    if (!(await panel().count())) await openPanel();
    await t.until(async () => (await field("a").inputValue()) === "Lagret svar", "svaret fra fila");
  });

  it("tekst skrevet mens et oppgavebytte venter på svaret, går ikke tapt", async () => {
    await t.casTypeAll("a)", "2 + 3");
    await openPanel();
    const held = await holdAnswers();
    await field("a").click();
    await t.page.keyboard.type("Først");
    await t.page.getByRole("button", { name: "Ny oppgave", exact: true }).click();
    await held.arrived();
    // Byttet venter på svaret; feltet tar ikke imot mer så lenge.
    assert.equal(
      await field("a").evaluate((el) => el.readOnly),
      true,
      "feltet er stengt under byttet",
    );
    await field("a").focus();
    await t.page.keyboard.type(" og mer");
    const shown = await field("a").inputValue();
    held.release();
    await t.until(async () => (await tabs().getByRole("tab").count()) === 2, "den nye oppgaven");
    await t.idle();
    await tab("Oppgave 1").click();
    await t.idle();
    // Det feltet viste før byttet, er det som står i oppgaven.
    await t.until(async () => (await field("a").inputValue()) === shown, "svaret tilbake");
    assert.equal((await t.rpc("answer_view")).sections[0].answer, shown);
    assert.equal(shown, "Først");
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

  // Solid 2-grunnlaget S1: `calmRevision` settes ved slutten av dra-bevegelsen, og endringen rett
  // etter må likevel gi en ny verdi, ellers henter panelet ikke på nytt.
  it("panelet følger endringen rett etter at et punkt er dratt", async () => {
    await t.casTypeAll("a)", "A := (1, 1)");
    await t.until(
      async () => (await t.casRows()).find((r) => r.defines === "A")?.shown,
      "punktet vises",
    );
    await openPanel();
    await field("a").waitFor();
    await t.drag([1, 1], [2, 2]);
    await t.until(async () => (await t.named("A"))?.text === "A = (2, 2)", "punktet er dratt");
    await t.idle();
    await t.casType("b)");
    await t.until(async () => (await field("b").count()) === 1, "svarfeltet for b)");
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
    await t.until(
      async () => (await t.rpc("answer_view")).sections[0]?.answer === "To.",
      "svaret i motoren",
    );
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
    await t.until(
      async () => (await t.rpc("answer_view")).orphans.length === 1,
      "svaret tilbake i motoren",
    );
    await orphan.waitFor();
  });

  it("«Angre» etter sletting trekkes når noe nytt er skrevet for bokstaven", async () => {
    await t.casTypeAll("a)", "1 + 1");
    await openPanel();
    await field("a").fill("Gammelt");
    await t.idle();
    await t.until(
      async () => (await t.rpc("answer_view")).sections[0]?.answer === "Gammelt",
      "svaret i motoren",
    );
    await t.rpc("cas_delete", { row: 1 });
    await t.casType("2 + 2");
    const orphan = panel().locator(".answer-orphan");
    await orphan.getByRole("button", { name: "Slett", exact: true }).click();
    const undo = t.page.locator(".toast-action", { hasText: "Angre" });
    await undo.waitFor();
    // Merket kommer tilbake, og eleven skriver et nytt svar før beskjeden er borte.
    await t.casType("a)");
    await field("a").fill("Nytt");
    const answerA = async () =>
      (await t.rpc("answer_view")).sections.find((s) => s.letter === "a")?.answer;
    await t.until(async () => (await answerA()) === "Nytt", "det nye svaret i motoren");
    // Beskjeden ville ellers stått i over 10 s; tilbudet er trukket med en gang.
    assert.equal(await undo.count(), 0, "tilbudet er trukket");
  });

  it("feltet følger bokstaven: får plassen en annen bokstav, står ikke markøren der", async () => {
    await t.casTypeAll("a)", "1 + 1", "b)", "2 + 2");
    await openPanel();
    const held = await holdAnswers();
    await field("a").click();
    await t.page.keyboard.type("Svar");
    await held.arrived();
    // Merket får en annen bokstav mens svaret er underveis; svaret hører fortsatt til a.
    await t.rpc("cas_eval", { row: 1, text: "c)", mode: "exact" });
    held.release();
    await panel().locator(".answer-orphan").waitFor();
    await t.idle();
    assert.notEqual(await focused(), "Svar på c)", "markøren står ikke i c-feltet");
    const view = await t.rpc("answer_view");
    assert.deepEqual(
      view.orphans.map((o) => [o.letter, o.text]),
      [["a", "Svar"]],
    );
    assert.equal(view.sections.find((s) => s.letter === "c")?.answer, "");
  });

  it("●/○ endres med ett klikk og kan angres", async () => {
    await t.casTypeAll("1 + 1", "1/0");
    await openPanel();
    const toggles = panel().locator(".answer-toggle");
    const pressed = async () =>
      Promise.all([0, 1].map((i) => toggles.nth(i).getAttribute("aria-pressed")));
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
    // Med tastaturet står fokus på knappen etter trykket.
    await toggles.nth(1).focus();
    await t.page.keyboard.press("Enter");
    await pressedAre(["false", "true"], "rad 2 inne");
    await t.idle();
    assert.equal(await focused(), "Ta rad 2 ut av besvarelsen", "fokus på knappen");
    // Raden står mellom hentingene, men viser det nye når den skrives om.
    await t.casField(1).fill("3 + 3");
    await t.casField(1).press("Enter");
    const first = panel().locator(".answer-row").first();
    await t.until(
      async () =>
        /3\s*\+\s*3/.test(await first.innerText()) && (await first.innerText()).includes("6"),
      "rad 1 skrevet om",
    );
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
