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
