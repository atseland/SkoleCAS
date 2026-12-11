// To flater, 2D og 3D: hver med sine egne objekter, sin egen CAS-logg og sin egen angrelogg. Det
// som er skrevet, merket eller halvveis på den ene flaten, skal ikke følge med til den andre.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { GL, start } from "./harness.mjs";

let t;

describe("To flater: 2D og 3D", () => {
  before(async () => (t = await start({ args: GL })), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const tab = (name) => t.tabs().getByRole("tab", { name, exact: true });
  /** Bytt fane og vent til flaten er tegnet: i 3D er det rommet, i 2D grafikken. */
  async function go(name) {
    await t.app(name);
    if (name === "3D") await t.page.locator(".space[data-quality]").waitFor();
    else await t.page.locator("#panel-graphics").waitFor();
    await t.idle();
  }
  const surface = async () => (await t.rpc("document_state")).surface;
  const undoButton = () =>
    t.page.locator(".topbar-actions").getByRole("button", { name: "Angre", exact: true });
  const redoButton = () =>
    t.page.locator(".topbar-actions").getByRole("button", { name: "Gjør om", exact: true });
  const lines = () => t.page.locator(".cas-row");
  const inputs = async () => (await t.casRows()).map((row) => row.input);

  it("en rad skrevet i 2D står ikke i 3D", async () => {
    await t.casType("A = (1, 2)");
    assert.deepEqual(await inputs(), ["A = (1, 2)"]);
    await go("3D");
    assert.equal(await surface(), "space");
    assert.deepEqual(await inputs(), [], "loggen i 3D er tom");
    assert.equal(await lines().count(), 0, "ingen rader vises i 3D");
    assert.deepEqual(await t.objects(), [], "ingen objekter i rommet");
    assert.equal(await t.casField(1).inputValue(), "", "inntastingen er tom");
  });

  it("en rad skrevet i 3D står ikke i 2D, og 2D-raden står der når en går tilbake", async () => {
    await t.casType("A = (1, 2)");
    await go("3D");
    await t.casType("M = (1, 0, 0)");
    assert.deepEqual(await inputs(), ["M = (1, 0, 0)"]);
    await go("2D");
    assert.equal(await surface(), "plane");
    assert.deepEqual(await inputs(), ["A = (1, 2)"]);
    assert.equal(await lines().count(), 1);
    assert.equal(await t.casField(1).inputValue(), "A = (1, 2)", "raden vises i loggen");
    // Og tilbake igjen: 3D-raden står der den ble satt.
    await go("3D");
    assert.deepEqual(await inputs(), ["M = (1, 0, 0)"]);
    assert.equal(await lines().count(), 1);
  });

  it("angre i den ene flaten rører ikke den andre, og knappene følger flaten", async () => {
    await t.casType("A = (1, 2)");
    await go("3D");
    await t.casType("M = (1, 0, 0)");
    assert.ok(await undoButton().isEnabled(), "3D har noe å angre");
    assert.ok(await redoButton().isDisabled(), "3D har ikke noe å gjøre om ennå");
    await undoButton().click();
    await t.until(async () => (await t.casRows()).length === 0, "3D-raden er angret");
    assert.ok(await redoButton().isEnabled(), "3D kan gjøre om");
    await go("2D");
    // 2D er urørt: raden står der, og angreknappen viser 2D sin logg.
    assert.deepEqual(await inputs(), ["A = (1, 2)"]);
    assert.ok(await undoButton().isEnabled(), "2D har noe å angre");
    assert.ok(await redoButton().isDisabled(), "2D har ikke angret noe");
    await go("3D");
    assert.ok(await redoButton().isEnabled(), "3D husker det som ble angret");
    await redoButton().click();
    await t.until(async () => (await t.casRows()).length === 1, "3D-raden er tilbake");
    await go("2D");
    assert.deepEqual(await inputs(), ["A = (1, 2)"], "gjør om i 3D rørte ikke 2D");
  });

  it("utvalget og det uferdige utkastet følger ikke med til den andre flaten", async () => {
    await t.casTypeAll("A = (1, 1)", "B = (2, 1)");
    await t.casLine(1).click({ modifiers: ["ControlOrMeta"], position: { x: 12, y: 12 } });
    await t.page.locator(".cas-row.marked").waitFor();
    // Et uferdig utkast på rad 3, i inntastingen nederst.
    await t.casField(3).fill("C = (3, 3");
    await go("3D");
    assert.equal(await t.page.locator(".cas-row.marked").count(), 0, "ingenting er merket i 3D");
    await t.casType("M = (1, 0, 0)");
    await t.casLine(1).click({ modifiers: ["ControlOrMeta"], position: { x: 12, y: 12 } });
    await t.page.locator(".cas-row.marked").waitFor();
    await t.casField(2).fill("N = (0, 1");
    await go("2D");
    // Merkingen er tømt; utkastet står der det ble skrevet.
    assert.equal(
      await t.page.locator(".cas-row.marked").count(),
      0,
      "merkingen følger ikke med tilbake",
    );
    assert.equal(await t.casField(3).inputValue(), "C = (3, 3", "utkastet i 2D står");
    await go("3D");
    assert.equal(await t.casField(2).inputValue(), "N = (0, 1", "utkastet i 3D står");
    assert.equal(await t.casField(3).count(), 0, "utkastet i 2D vises ikke som rad 3 i 3D");
  });

  it("et verktøy som er halvveis i 2D, avbrytes på 2D og ikke på 3D", async () => {
    await t.tool("Linjestykke");
    await t.click(-2, 0);
    assert.equal((await t.rpc("document_state")).surface, "plane");
    await go("3D");
    await go("2D");
    // Ingenting er halvveis: verktøyet ble avbrutt på flaten det startet på.
    assert.equal(await t.rpc("tool_cancel"), false);
    assert.deepEqual(await t.objects(), []);
  });

  it("begge fanene starter med grafikken synlig og en delelinje som kan dras", async () => {
    for (const [name, panel] of [
      ["2D", "#panel-graphics"],
      ["3D", "#panel-graphics3d"],
    ]) {
      await go(name);
      assert.equal(await t.page.locator(panel).isVisible(), true, `grafikken i ${name}`);
      const splitter = t.page.getByRole("separator", { name: "Bredden på panelet" });
      assert.equal(await splitter.count(), 1, `delelinjen i ${name}`);
      const width = Number(await splitter.getAttribute("aria-valuenow"));
      await splitter.focus();
      await t.page.keyboard.press("ArrowRight");
      await t.until(
        async () => Number(await splitter.getAttribute("aria-valuenow")) > width,
        `bredden i ${name}`,
      );
      // Dra med musen.
      const box = await splitter.boundingBox();
      const before = Number(await splitter.getAttribute("aria-valuenow"));
      await t.page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      await t.page.mouse.down();
      await t.page.mouse.move(box.x + box.width / 2 - 60, box.y + box.height / 2, { steps: 6 });
      await t.page.mouse.up();
      await t.until(
        async () => Number(await splitter.getAttribute("aria-valuenow")) < before,
        `draget i ${name}`,
      );
      assert.equal(
        await t.page.locator(panel).isVisible(),
        true,
        `grafikken er med etter dragingen i ${name}`,
      );
    }
  });

  it("rask veksling: siste valg vinner, og flatene blandes ikke", async () => {
    await t.casType("A = (1, 2)");
    await go("3D");
    await t.casType("M = (1, 0, 0)");
    await go("2D");
    // Uten å vente mellom klikkene.
    for (const name of ["3D", "2D", "3D", "2D", "3D", "2D"]) await tab(name).click();
    await t.idle();
    await t.page.locator("#panel-graphics").waitFor();
    assert.equal(await surface(), "plane");
    assert.deepEqual(await inputs(), ["A = (1, 2)"]);
    assert.equal(await t.page.locator(".space").count(), 0, "ingen 3D-visning i 2D");
    assert.equal(await t.casField(1).inputValue(), "A = (1, 2)");
    for (const name of ["3D", "2D", "3D"]) await tab(name).click();
    await t.idle();
    await t.page.locator(".space[data-quality]").waitFor();
    assert.equal(await surface(), "space");
    assert.deepEqual(await inputs(), ["M = (1, 0, 0)"]);
    assert.equal(await t.page.locator("#panel-graphics").count(), 0, "ingen 2D-grafikk i 3D");
    assert.equal(await t.casField(1).inputValue(), "M = (1, 0, 0)");
  });

  /**
   * Hold svaret på første kall av `command` tilbake til `release()`. Motoren har da utført kallet, og
   * grensesnittet venter på svaret (kallene fra siden går i kø, så ingenting sendes forbi det).
   */
  async function holdReply(command) {
    let release;
    let arrive;
    const released = new Promise((done) => (release = done));
    const arrived = new Promise((done) => (arrive = done));
    let held = false;
    await t.page.route("**/rpc", async (route) => {
      if (held || route.request().postDataJSON()?.command !== command) return route.fallback();
      held = true;
      const response = await route.fetch();
      arrive();
      await released;
      await route.fulfill({ response });
    });
    return { arrived, release };
  }

  it("et sent svar fra 2D rører ikke utkastene i 3D, og utkastet som ble skrevet videre følger raden", async () => {
    // Utkast i 3D på rad 1.
    await go("3D");
    await t.casField(1).fill("M = (1");
    await go("2D");
    // Send inn 2D-raden og skriv videre mens svaret er underveis; så bytt flate før svaret kommer.
    await t.casField(1).fill("A = (1, 2)");
    await t.idle();
    const hold = await holdReply("cas_eval");
    await t.casField(1).press("Enter");
    await hold.arrived;
    await t.casField(1).fill("A = (1, 2) + 1");
    await tab("3D").click();
    hold.release();
    await t.page.locator(".space[data-quality]").waitFor();
    await t.page.unroute("**/rpc");
    await t.idle();
    assert.equal(await t.casField(1).inputValue(), "M = (1", "3D-utkastet står på rad 1");
    assert.equal(await t.casField(2).count(), 0, "2D-utkastet ble ikke flyttet til rad 2 i 3D");
    await go("2D");
    assert.deepEqual(await inputs(), ["A = (1, 2)"]);
    assert.equal(
      await t.casField(1).inputValue(),
      "A = (1, 2)",
      "utkastet ligger ikke over den lagrede raden",
    );
    assert.equal(
      await t.casField(2).inputValue(),
      "A = (1, 2) + 1",
      "det som ble skrevet videre, står i feltet nederst",
    );
  });

  it("hvert kall til motoren sier hvilken flate det gjelder", async () => {
    const sent = [];
    await t.page.route("**/rpc", (route) => {
      const { command, args } = route.request().postDataJSON();
      if (command === "cas_eval") sent.push([args.text, args.surface]);
      return route.fallback();
    });
    await t.casType("A = (1, 2)");
    await go("3D");
    await t.casType("M = (1, 0, 0)");
    await t.page.unroute("**/rpc");
    assert.deepEqual(sent, [
      ["A = (1, 2)", "plane"],
      ["M = (1, 0, 0)", "space"],
    ]);
  });

  it("en utregning som venter i køen når flaten byttes, havner likevel på sin egen flate", async () => {
    await t.casType("A = (1, 2)");
    await t.idle();
    // Rad 1 skrives om og holdes tilbake; rad 2 står da i kø bak den, og flaten byttes før den sendes.
    const hold = await holdReply("cas_eval");
    await t.casField(1).fill("A = (1, 3)");
    await t.casField(1).press("Enter");
    await hold.arrived;
    await t.casField(2).fill("B = (5, 6)");
    await t.casField(2).press("Enter");
    await tab("3D").click();
    hold.release();
    await t.page.locator(".space[data-quality]").waitFor();
    await t.page.unroute("**/rpc");
    await t.idle();
    assert.deepEqual(await inputs(), [], "ingenting havnet i 3D");
    await go("2D");
    assert.deepEqual(await inputs(), ["A = (1, 3)", "B = (5, 6)"], "begge radene står i 2D");
  });

  it("en romrad i 2D tilbyr «Flytt til 3D»: raden går til 3D og er borte i 2D", async () => {
    await t.casType("(1, 2, 3)", { rejected: true });
    const move = t.page.getByRole("button", { name: "Flytt til 3D", exact: true });
    await move.waitFor();
    await move.click();
    await t.page.locator(".space[data-quality]").waitFor();
    await t.idle();
    assert.equal(await surface(), "space");
    assert.deepEqual(await inputs(), ["(1, 2, 3)"]);
    assert.equal(await tab("3D").getAttribute("aria-selected"), "true");
    await go("2D");
    assert.deepEqual(await inputs(), [], "2D-raden er borte");
  });

  it("«Flytt til 3D» legger raden over et uferdig utkast nederst i 3D", async () => {
    await go("3D");
    await t.casType("M = (1, 0, 0)");
    await t.casField(2).fill("N = (0, 1");
    await go("2D");
    await t.casType("(1, 2, 3)", { rejected: true });
    await t.page.getByRole("button", { name: "Flytt til 3D", exact: true }).click();
    await t.page.locator(".space[data-quality]").waitFor();
    await t.idle();
    assert.deepEqual(await inputs(), ["M = (1, 0, 0)", "(1, 2, 3)"]);
    assert.equal(
      await t.casField(2).inputValue(),
      "(1, 2, 3)",
      "den flyttede raden er ikke dekket av utkastet",
    );
    assert.equal(await t.casField(3).inputValue(), "N = (0, 1", "utkastet står nederst");
  });

  it("et dobbeltklikk på «Flytt til 3D» flytter bare én rad", async () => {
    await t.casType("(1, 2, 3)", { rejected: true });
    await t.casType("(4, 5, 6)", { rejected: true });
    await t.page.getByRole("button", { name: "Flytt til 3D", exact: true }).first().dblclick();
    await t.page.locator(".space[data-quality]").waitFor();
    await t.idle();
    assert.deepEqual(await inputs(), ["(1, 2, 3)"]);
    await go("2D");
    assert.deepEqual(await inputs(), ["(4, 5, 6)"], "den andre raden står i 2D");
  });

  it("et plant punkt i 3D tilbyr «Mente du: (2, 1, 0)», og et klikk regner ut det", async () => {
    await go("3D");
    await t.casType("(2, 1)", { rejected: true });
    const rewrite = t.page.getByRole("button", { name: "Mente du: (2, 1, 0)", exact: true });
    await rewrite.waitFor();
    await rewrite.click();
    await t.until(async () => (await inputs()).join() === "(2, 1, 0)", "at raden er skrevet om");
    assert.equal(
      await t.page.getByRole("button", { name: /^Mente du/ }).count(),
      0,
      "tilbudet er borte",
    );
    assert.equal(await surface(), "space");
  });

  it("Verditabell finnes bare i 2D", async () => {
    const table = () =>
      t.page
        .locator("#panel-cas .panelhode")
        .getByRole("button", { name: "Verditabell", exact: true });
    assert.equal(await table().count(), 1, "2D");
    await go("3D");
    assert.equal(await table().count(), 0, "3D");
    await go("2D");
    assert.equal(await table().count(), 1, "2D igjen");
  });

  it("feiler byttet av flate, går fanen tilbake og arbeidsflaten blir ikke tom", async () => {
    await t.casType("A = (1, 2)");
    await t.page.route("**/rpc", (route) =>
      route.request().postDataJSON()?.command === "set_surface"
        ? route.fulfill({ status: 500, body: "feil" })
        : route.fallback(),
    );
    await tab("3D").click();
    await t.until(
      async () => (await tab("2D").getAttribute("aria-selected")) === "true",
      "fanen går tilbake til 2D",
    );
    await t.page.unroute("**/rpc");
    await t.page.locator("#panel-graphics").waitFor();
    await t.idle();
    assert.equal(await surface(), "plane");
    assert.deepEqual(await inputs(), ["A = (1, 2)"]);
    assert.equal(await t.casField(1).inputValue(), "A = (1, 2)");
    // Feilen er meldt til brukeren og er ventet her.
    t.errors.length = 0;
    // Byttet virker igjen etterpå.
    await go("3D");
    assert.equal(await surface(), "space");
  });

  it("lagre og åpne bevarer begge flatene", async () => {
    await t.casType("A = (1, 2)");
    await go("3D");
    await t.casType("M = (1, 0, 0)");
    await t.rpc("test_set_dialog_path", { name: "to-flater.skcas" });
    await t.page.keyboard.press("Control+s");
    await t.until(async () => !(await t.rpc("document_state")).dirty, "at dokumentet er lagret");
    await t.rpc("new_document");
    await t.reload();
    assert.deepEqual(await inputs(), [], "det nye dokumentet er tomt");
    await t.page.keyboard.press("Control+o");
    await t.until(
      async () => (await t.casRows()).length > 0 || (await surface()) === "space",
      "at fila er åpnet",
    );
    // Fanen som var framme da fila ble lagret, er framme igjen, med sin logg.
    await t.page.locator(".space[data-quality]").waitFor();
    await t.idle();
    assert.deepEqual(await inputs(), ["M = (1, 0, 0)"]);
    await go("2D");
    assert.deepEqual(await inputs(), ["A = (1, 2)"]);
    assert.equal(await t.casField(1).inputValue(), "A = (1, 2)");
  });
});
