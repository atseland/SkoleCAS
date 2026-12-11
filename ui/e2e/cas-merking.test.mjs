// Spor M: det som fantes i Utforsk og nå gjøres på CAS-raden. Kjeglesnitt i generell form og
// standardform (M1), merking av flere objekter med Ctrl/Cmd-klikk i loggen og i grafikken (M2),
// Derivert og Integral i radmenyen (N2), og F2 og Ctrl/Cmd+D på raden (N3).
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("CAS-raden: form, merking, analyse og taster", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const marked = () => t.page.locator(".cas-row.marked");
  const functions = async () =>
    (await t.objects()).filter((o) => o.kind === "function").map((o) => o.name);

  /** Ctrl-klikk (Cmd på macOS) i punktet `(x, y)` i grafikken. Bør flyttes til harness.mjs. */
  async function markAt(x, y) {
    const [sx, sy] = await t.screen(x, y);
    await t.page.mouse.move(sx, sy);
    await t.page.keyboard.down("ControlOrMeta");
    await t.page.mouse.click(sx, sy);
    await t.page.keyboard.up("ControlOrMeta");
    await t.idle();
  }

  it("viser kjeglesnittet i generell form og tilbake fra menyen på raden", async () => {
    const row = await t.casType("x^2/9 + y^2/4 = 1");
    await t.casMenuItem(row, "Vis generell form");
    await t.until(
      async () => (await t.objects()).find((o) => o.kind === "conic")?.conic.general,
      "generell form",
    );
    await t.until(
      async () => (await t.casLine(row).innerText()).includes("36"),
      "likningen i raden",
    );
    // Navnet står alltid i raden og likninger bruker kolonformen (V1, 59e9cbc9); raden er skrevet uten navn, så motoren gir det.
    assert.equal(await t.casAnswer(row), "c: 4x^2 + 9y^2 - 36 = 0");
    await t.casMenuItem(row, "Vis standardform");
    await t.until(
      async () => (await t.casAnswer(row)) === "c: x^2/9 + y^2/4 = 1",
      "standardform igjen",
    );
  });

  it("svarer med likningen på en figurrad med kjeglesnitt, i formen som er valgt", async () => {
    await t.casTypeAll("F := (-2, 0)", "G := (2, 0)", "P := (0, 2)");
    const row = await t.casType("k := Ellipse(F, G, P)");
    await t.until(async () => (await t.casAnswer(row)) === "x^2/8 + y^2/4 = 1", "standardformen");
    await t.casMenuItem(row, "Vis generell form");
    await t.until(async () => (await t.casAnswer(row)) === "x^2 + 2y^2 - 8 = 0", "generell form");
  });

  it("merker flere rader med Ctrl/Cmd-klikk og viser egenskapene for alle", async () => {
    await t.casTypeAll("A := (1, 1)", "B := (2, 1)");
    // Klikket treffer radnummeret og feltet; ingen av dem gjør noe annet enn å merke.
    await t.casLine(1).click({ modifiers: ["ControlOrMeta"], position: { x: 12, y: 12 } });
    await t.casLine(2).click({ modifiers: ["ControlOrMeta"] });
    await t.until(async () => (await marked().count()) === 2, "to merkede rader");
    assert.equal(await t.casField(3).inputValue(), "", "radnummeret satte ikke inn $1");
    await t.casProperties(2);
    await t.properties("Egenskaper for 2 objekter").waitFor();
    await t.page.keyboard.press("Escape");
    await t.idle();
    // Ctrl/Cmd-klikk igjen tar bort merket; et vanlig klikk i en rad tar bort resten.
    await t.casLine(1).click({ modifiers: ["ControlOrMeta"] });
    await t.until(async () => (await marked().count()) === 1, "én merket rad");
    await t.casField(1).click();
    await t.until(async () => (await marked().count()) === 0, "ingen merket");
  });

  // Solid 2-grunnlaget S4: kunngjøringen sier tilstanden etter merkingen, ikke den før.
  it("Ctrl/Cmd+Skift+mellomrom merker raden og sier den nye tilstanden", async () => {
    await t.casType("A := (1, 1)");
    const announcer = t.page.locator("[data-announcer]");
    await t.casField(1).focus();
    await t.page.keyboard.press("ControlOrMeta+Shift+Space");
    await t.until(async () => (await announcer.textContent()) === "Rad 1 er merket", "«merket»");
    assert.equal(await marked().count(), 1);
    await t.page.keyboard.press("ControlOrMeta+Shift+Space");
    await t.until(
      async () => (await announcer.textContent()) === "Rad 1 er ikke merket lenger",
      "«ikke merket»",
    );
    assert.equal(await marked().count(), 0);
  });

  it("merker objekter i grafikken med Ctrl/Cmd-klikk, og raden som eier dem", async () => {
    await t.casTypeAll("A := (1, 1)", "B := (-2, 2)");
    await t.until(async () => (await t.casRows()).every((r) => r.shown), "punktene vises");
    await markAt(1, 1);
    await markAt(-2, 2);
    await t.until(async () => (await marked().count()) === 2, "radene til begge punktene");
    // Punktet ble ikke dratt av klikket.
    assert.equal((await t.named("A")).text, "A = (1, 1)");
    // Et klikk på tomt lerret tar bort merkingen.
    await t.click(3, -3);
    await t.until(async () => (await marked().count()) === 0, "ingen merket");
  });

  it("tar ikke med merkingen til et nytt dokument", async () => {
    await t.casType("f(x) := x");
    await t.casLine(1).click({ modifiers: ["ControlOrMeta"] });
    await marked().waitFor();
    // Som `newDocument` i document-state.test.mjs; bør flyttes til harness.mjs.
    const before = (await t.rpc("document_state")).generation;
    await t.idle();
    await t.page.keyboard.press("Control+n");
    await t.idle();
    const discard = t.page.getByRole("dialog").getByRole("button", { name: "Ikke lagre" });
    if (await discard.count()) await discard.click();
    await t.until(
      async () => (await t.rpc("document_state")).generation !== before,
      "det nye dokumentet",
    );
    await t.casType("g(x) := x");
    assert.equal(await marked().count(), 0);
  });

  it("lager den deriverte som en ny rad og fyller inn Integral fra menyen", async () => {
    const row = await t.casType("s(t) := t^3");
    await t.casMenuItem(row, "Derivert");
    await t.until(async () => (await functions()).includes("s'"), "den deriverte");
    const rows = await t.casRows();
    assert.equal(rows.at(-1).input, "s'(t) := Derivert(s)");
    assert.equal(rows.at(-1).output.text, "s'(t) = 3*t^2");
    assert.equal(rows.at(-1).shown, true);
    // En gang til lager ingen ny rad; markøren går til den som finnes.
    await t.casMenuItem(row, "Derivert");
    await t.idle();
    assert.equal((await t.casRows()).length, rows.length);

    await t.casMenuItem(row, "Integral …");
    const composer = t.casField(rows.length + 1);
    await t.until(
      async () => (await composer.inputValue()) === "Integral(s; ",
      "teksten i inntastingen",
    );
    await t.until(
      () => composer.evaluate((e) => e === document.activeElement),
      "fokus i inntastingen",
    );
    await t.page.keyboard.type("0, 2)");
    await composer.press("Enter");
    await t.until(async () => (await t.casAnswer(rows.length + 1)) === "4", "integralet");
  });

  it("dupliserer med Ctrl/Cmd+D og gir nytt navn med F2 på raden", async () => {
    const row = await t.casType("f(x) := x^2");
    await t.casField(row).focus();
    await t.page.keyboard.press("ControlOrMeta+d");
    await t.until(async () => (await functions()).length === 2, "kopien");
    assert.equal(await t.casField(row).inputValue(), "f(x) := x^2", "teksten i raden er urørt");
    await t.casField(row).focus();
    await t.page.keyboard.press("F2");
    const dialog = t.page.getByRole("dialog", { name: "Gi f nytt navn" });
    await dialog.getByRole("textbox", { name: "Nytt navn" }).fill("p");
    await dialog.getByRole("button", { name: "Gi nytt navn", exact: true }).click();
    await t.closed(dialog);
    await t.until(async () => (await functions()).includes("p"), "det nye navnet");
  });
});
