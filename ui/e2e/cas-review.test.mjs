// Funn fra Codex-reviewen av UI-et i én flate (U1–U11): hver test gjenskaper feilen først.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("CAS-flaten: funn fra reviewen", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const inputs = async () => (await t.casRows()).map((r) => r.input);

  // U1: utkast, aktiv rad og ventende operasjoner følger raden når gliderne settes inn over.
  it("U1: utkastet følger raden når «Lag glidere» setter inn rader over den", async () => {
    await t.casType("f(x) := a x");
    await t.casType("2 + 2");
    await t.casField(2).fill("2 + 3");
    await t.casLine(1).locator(".cas-make-sliders").getByRole("button", { name: /^Lag glider/ }).click();
    await t.until(async () => (await t.casRows()).length === 3, "gliderraden er satt inn");
    await t.idle();
    await t.casField(3).waitFor();
    assert.deepEqual(await inputs(), ["a := 1", "f(x) := a x", "2 + 2"]);
    assert.equal(await t.casField(2).inputValue(), "f(x) := a x", "funksjonen er urørt");
    assert.equal(await t.casField(3).inputValue(), "2 + 3", "utkastet står på raden det hørte til");
    await t.casField(3).press("Enter");
    await t.until(async () => (await inputs())[2] === "2 + 3", "raden er lagret");
    assert.equal((await inputs())[1], "f(x) := a x", "funksjonen ble ikke erstattet");
  });

  const dirty = async () => (await t.rpc("document_state")).dirty;

  // U2: Ctrl+S gjelder bare fra Egenskaper-dialogen, ikke fra «Lagre endringene?».
  it("U2: Ctrl+S i spørsmålet «Lagre endringene?» lagrer ikke", async () => {
    await t.casType("A := (1, 2)");
    await t.until(dirty, "ulagret dokument");
    await t.rpc("test_set_dialog_path", { name: "u2.skcas" });
    await t.idle();
    await t.page.keyboard.press("Control+n");
    const dialog = t.page.getByRole("dialog", { name: "Lagre endringene?" });
    await dialog.waitFor();
    await dialog.getByRole("button", { name: "Avbryt" }).focus();
    await t.page.keyboard.press("Control+s");
    await t.idle();
    await new Promise((done) => setTimeout(done, 500));
    assert.equal(await dirty(), true, "dokumentet ble lagret mens spørsmålet ventet");
    assert.equal((await t.page.title()).startsWith("u2"), false, "filen fikk navn");
    await dialog.getByRole("button", { name: "Avbryt" }).click();
  });

  // U3: en avvist endring i Egenskaper stopper lagringen.
  it("U3: ugyldig «Vis bare når» og Ctrl+S før feltet forlates lagrer ikke", async () => {
    await t.casType("A := (1, 2)");
    const box = await t.casProperties(1);
    await box.getByRole("tab", { name: "Avansert" }).click();
    await box.getByRole("textbox", { name: "Vis bare når" }).fill("a >");
    await t.rpc("test_set_dialog_path", { name: "u3.skcas" });
    await t.page.keyboard.press("Control+s");
    await t.idle();
    await new Promise((done) => setTimeout(done, 500));
    assert.equal((await t.page.title()).startsWith("u3"), false, "filen ble lagret med en avvist endring");
    await box.getByRole("alert").waitFor();
    await box.getByRole("textbox", { name: "Vis bare når" }).fill("");
    await t.page.keyboard.press("Control+s");
    await t.until(async () => (await t.page.title()).startsWith("u3"), "lagring når endringen er gyldig");
    await box.getByRole("button", { name: "Ferdig", exact: true }).click();
  });

  // U4: merkingen avstemmes mot objektene.
  it("U4: et slettet objekt blir ikke stående merket", async () => {
    await t.casTypeAll("A := (1, 1)", "B := (2, 1)");
    await t.until(async () => (await t.casRows()).every((r) => r.shown), "punktene vises");
    await t.casLine(1).click({ modifiers: ["ControlOrMeta"], position: { x: 12, y: 12 } });
    await t.casLine(2).click({ modifiers: ["ControlOrMeta"] });
    await t.until(async () => (await t.page.locator(".cas-row.marked").count()) === 2, "to merkede rader");
    await t.casField(1).focus();
    await t.page.getByRole("button", { name: "Slett rad 1" }).click();
    await t.until(async () => (await t.casRows()).length === 1, "A er slettet");
    await t.idle();
    const box = await t.casProperties(1);
    assert.equal(await box.getAttribute("aria-label"), "Egenskaper for B", "bare B finnes");
    await box.getByRole("button", { name: "Ferdig", exact: true }).click();
  });

  const functions = async () => (await t.objects()).filter((o) => o.kind === "function").map((o) => o.name);

  // U5: hurtigtastene virker på objektet bare når feltet viser den lagrede teksten.
  it("U5: Ctrl/Cmd+D og F2 gjør ingenting mens raden har et endret utkast", async () => {
    const row = await t.casType("f(x) := x^2");
    await t.until(async () => (await functions()).length === 1, "funksjonen vises");
    await t.casField(row).fill("f(x) := x^3");
    await t.page.keyboard.press("ControlOrMeta+d");
    await t.page.keyboard.press("F2");
    await t.idle();
    assert.equal((await functions()).length, 1, "kopi ble laget av det lagrede objektet");
    assert.equal(await t.page.getByRole("dialog").count(), 0, "navnedialogen åpnet");
    assert.equal(await t.casField(row).inputValue(), "f(x) := x^3", "utkastet er urørt");
    // Forkastes utkastet, virker tastene igjen.
    await t.casField(row).press("Escape");
    await t.page.keyboard.press("ControlOrMeta+d");
    await t.until(async () => (await functions()).length === 2, "kopien når raden er uendret");
  });

  // U6: «Integral …» mister ikke et halvferdig utkast nederst.
  it("U6: Integral fra menyen setter malen inn i utkastet i stedet for å erstatte det", async () => {
    const row = await t.casType("f(x) := x^2");
    const composer = t.casField(row + 1);
    await composer.fill("5 + ");
    await t.casMenuItem(row, "Integral …");
    await t.until(async () => (await composer.inputValue()) === "5 + Integral(f; ", "utkastet med malen");
  });

  it("U1: utkastet følger raden også når gliderne angres", async () => {
    await t.casType("f(x) := a x");
    await t.casType("2 + 2");
    await t.casLine(1).locator(".cas-make-sliders").getByRole("button", { name: /^Lag glider/ }).click();
    await t.until(async () => (await t.casRows()).length === 3, "gliderraden er satt inn");
    await t.casField(3).fill("2 + 3");
    await t.page.getByRole("button", { name: "Angre", exact: true }).click();
    await t.until(async () => (await t.casRows()).length === 2, "gliderraden er angret");
    await t.idle();
    assert.equal(await t.casField(2).inputValue(), "2 + 3", "utkastet følger raden ved angre");
  });
});
