// Oppgavefanene under toppfeltet: hver oppgave har sin egen f, sitt regneark, sin Python og sin
// angring. Fanene velges, legges til, får nytt navn og slettes (med spørsmål og angring).
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("Oppgavefaner", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const list = () => t.page.getByRole("tablist", { name: "Oppgave", exact: true });
  const tab = (name) => list().getByRole("tab", { name, exact: true });
  const names = async () => (await list().getByRole("tab").allInnerTexts()).map((s) => s.trim());
  const selected = (name) =>
    t.until(async () => (await tab(name).getAttribute("aria-selected")) === "true", name);
  const f = async () => (await t.named("f"))?.text;

  async function add() {
    const before = (await names()).length;
    await t.page.getByRole("button", { name: "Ny oppgave", exact: true }).click();
    await t.until(async () => (await names()).length === before + 1, "den nye oppgaven");
    await t.idle();
  }

  async function select(name) {
    await tab(name).click();
    await selected(name);
    await t.idle();
  }

  /** To oppgaver med hver sin f, sitt regneark og sitt Python-program. */
  async function twoTasks() {
    await t.type("f(x) = x^2");
    await t.rpc("sheet_set", { cell: "A1", text: "1" });
    await t.rpc("python_set_code", { text: "print(1)" });
    await add();
    await selected("Oppgave 2");
    await t.type("f(x) = x + 1");
    await t.rpc("sheet_set", { cell: "A1", text: "2" });
    await t.rpc("python_set_code", { text: "print(2)" });
  }

  async function assertTwoTasks() {
    assert.deepEqual(await names(), ["Oppgave 1", "Oppgave 2"]);
    for (const [name, rhs, cell, code] of [
      ["Oppgave 1", /x\^2|x²/, "1", "print(1)"],
      ["Oppgave 2", /x \+ 1$/, "2", "print(2)"],
    ]) {
      await select(name);
      assert.match(await f(), rhs, name);
      assert.equal((await t.rpc("sheet_cell", { cell: "A1" })).input, cell, name);
      assert.equal((await t.rpc("python_code")).text, code, name);
      assert.equal((await t.casRows()).length, 1, `${name}: én CAS-rad`);
    }
  }

  it("et nytt dokument har én oppgave, uten sletteknapp", async () => {
    assert.deepEqual(await names(), ["Oppgave 1"]);
    await selected("Oppgave 1");
    assert.equal(await t.page.getByRole("button", { name: /^Slett Oppgave/ }).count(), 0);
  });

  it("hver oppgave har sin egen f, sitt regneark, sin Python og sin angring", async () => {
    await twoTasks();
    await assertTwoTasks();
    // Angre i oppgave 2 rører ikke oppgave 1.
    await select("Oppgave 2");
    await t.page.evaluate(() => document.activeElement?.blur?.());
    await t.page.keyboard.press("Control+z");
    await t.page.keyboard.press("Control+z");
    await t.until(async () => (await f()) === undefined, "angringen");
    await select("Oppgave 1");
    assert.match(await f(), /x/);
  });

  it("et bytte henter visningen for oppgaven det byttes til, uten feilmelding", async () => {
    // Visningen hentes med en gang listen er satt; spør den for den gamle oppgaven, avviser motoren det.
    await add();
    await selected("Oppgave 2");
    await select("Oppgave 1");
    const sent = [];
    const listen = (r) => {
      const body = r.postDataJSON?.();
      if (body?.command === "view_state") sent.push(body.args?.task);
    };
    t.page.on("request", listen);
    await select("Oppgave 2");
    await t.idle();
    t.page.off("request", listen);
    const { tasks, active } = await t.rpc("task_list");
    assert.equal(active, tasks[1].id, "oppgave 2 er valgt");
    assert.ok(sent.length > 0, "visningen hentes ved byttet");
    assert.deepEqual([...new Set(sent)], [active], "visningen hentes for oppgaven det byttes til");
    assert.equal(
      await t.page.locator(".error-toast").count(),
      0,
      await t.page.locator(".toasts").innerText(),
    );
  });

  it("lagre og åpne gir alle oppgavene tilbake", async () => {
    await twoTasks();
    await t.rpc("test_set_dialog_path", { name: "oppgaver.skcas" });
    await t.page.keyboard.press("Control+s");
    await t.until(async () => (await t.page.title()) === "oppgaver – SkoleCAS", "lagringen");
    await t.menu("Ny");
    await t.until(
      async () => (await names()).length === 1 && (await f()) === undefined,
      "nytt dokument",
    );
    await t.page.keyboard.press("Control+o");
    await t.until(async () => (await names()).length === 2, "åpningen");
    await selected("Oppgave 1");
    await assertTwoTasks();
    // Å bytte oppgave er ingen endring.
    assert.equal((await t.rpc("document_state")).dirty, false);
  });

  it("det som er skrevet i panelene, men ikke sendt, følger oppgaven det ble skrevet i", async () => {
    // Kallene bærer oppgaven de ble sendt fra; motoren avviser dem etter et bytte.
    const sent = [];
    t.page.on("request", (request) => {
      const body = request.postData() ?? "";
      if (request.url().endsWith("/rpc") && body.includes('"python_set_code"'))
        sent.push(JSON.parse(body));
    });
    // CAS: en rad uten Enter, og så en ny oppgave.
    await t.casOpen();
    await t.casField(1).fill("g(x) = 2x");
    await add();
    await selected("Oppgave 2");
    await t.casOpen();
    assert.equal(await t.casField(1).inputValue(), "", "utkastet hører til oppgave 1");
    // Python: skrevet i editoren; panelet venter litt før det sender.
    await t.app("Python");
    await t.page.locator(".cm-content").click();
    await t.page.keyboard.type("print(2)");
    // Krysset spør, for programmet sendes før det avgjøres om oppgaven er tom.
    await t.page.getByRole("button", { name: "Slett Oppgave 2", exact: true }).click();
    const dialog = t.page.getByRole("dialog", { name: "Slette Oppgave 2?" });
    await dialog.getByRole("button", { name: "Avbryt", exact: true }).click();
    await t.page.locator(".cm-content").click();
    await t.page.keyboard.type("# b");
    await tab("Oppgave 1").click();
    await selected("Oppgave 1");
    await t.idle();
    await t.casOpen();
    assert.equal(await t.casField(1).inputValue(), "g(x) = 2x", "CAS-utkastet i oppgave 1");
    assert.equal((await t.rpc("python_code")).text, "", "oppgave 1 har ikke fått Python");
    await select("Oppgave 2");
    // Editoren begynner med et eksempelprogram; det skrevne står etter det.
    assert.match((await t.rpc("python_code")).text, /print\(2\)# b$/);
    await t.app("Python");
    assert.match(await t.page.locator(".cm-content").innerText(), /print\(2\)# b$/);
    const second = Number(await tab("Oppgave 2").getAttribute("data-task"));
    assert.ok(sent.length > 0, "programmet ble sendt");
    assert.ok(
      sent.every((call) => call.args.task === second),
      JSON.stringify(sent.map((c) => c.args.task)),
    );
  });

  it("to raske klikk på fanene ender på den siste", async () => {
    await twoTasks();
    await tab("Oppgave 1").click();
    await tab("Oppgave 2").click();
    await selected("Oppgave 2");
    await t.idle();
    assert.match(await f(), /x \+ 1$/);
    assert.equal(await tab("Oppgave 1").getAttribute("aria-selected"), "false");
  });

  it("dobbeltklikk gir nytt navn; Escape avbryter", async () => {
    await tab("Oppgave 1").dblclick();
    const field = t.page.getByLabel("Navn på oppgaven");
    await field.fill("Derivasjon");
    await field.press("Enter");
    await tab("Derivasjon").waitFor();
    assert.ok(
      await tab("Derivasjon").evaluate((el) => el === document.activeElement),
      "fokus tilbake på fanen",
    );
    await tab("Derivasjon").dblclick();
    await field.fill("Noe annet");
    await field.press("Escape");
    await tab("Derivasjon").waitFor();
    assert.deepEqual(await names(), ["Derivasjon"]);
    assert.equal((await t.rpc("document_state")).dirty, true);
  });

  it("en oppgave med innhold slettes etter et spørsmål og kan angres; en tom slettes rett", async () => {
    await twoTasks();
    await t.page.getByRole("button", { name: "Slett Oppgave 2", exact: true }).click();
    const dialog = t.page.getByRole("dialog", { name: "Slette Oppgave 2?" });
    await dialog.getByRole("button", { name: "Avbryt", exact: true }).click();
    assert.deepEqual(await names(), ["Oppgave 1", "Oppgave 2"]);
    await t.page.getByRole("button", { name: "Slett Oppgave 2", exact: true }).click();
    await dialog.getByRole("button", { name: "Slett", exact: true }).click();
    await t.until(async () => (await names()).length === 1, "slettingen");
    await selected("Oppgave 1");
    assert.match(await f(), /x/);
    await t.page.locator(".toast").getByRole("button", { name: "Angre", exact: true }).click();
    await t.until(async () => (await names()).length === 2, "angringen");
    await selected("Oppgave 2");
    assert.match(await f(), /x \+ 1$/);
    // En tom oppgave spør ikke.
    await add();
    await t.page.getByRole("button", { name: "Slett Oppgave 3", exact: true }).click();
    await t.until(async () => (await names()).length === 2, "den tomme er slettet");
    assert.equal(await t.page.getByRole("dialog").count(), 0);
  });

  it("piltastene flytter fokus mellom fanene, og Enter velger", async () => {
    await add();
    await tab("Oppgave 2").focus();
    await t.page.keyboard.press("ArrowLeft");
    assert.ok(await tab("Oppgave 1").evaluate((el) => el === document.activeElement));
    await t.page.keyboard.press("Enter");
    await selected("Oppgave 1");
  });
});
