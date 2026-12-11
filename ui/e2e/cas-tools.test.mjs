// Verktøykolonnen i CAS-flaten (spor 1V i docs/en-flate.md): hele verktøysettet fra Geometri og Graf,
// «Alle verktøy», festet og sist brukt, tastene 1–6 og Steg for steg. Det verktøyene lager, blir rader.
// Verktøy som ennå ikke gir rad i CAS (V1–V6 i en-flate.md), testes bare for at de kan velges.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("verktøyene i CAS-flaten", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(async () => {
    await t.reset();
    await t.app("2D");
  });
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const column = () => t.page.getByRole("toolbar", { name: "Konstruksjonsverktøy" });
  const button = (name) => column().getByRole("button", { name, exact: true });
  const allTools = () => t.page.getByRole("dialog", { name: "Alle verktøy", exact: true });
  const rows = () => t.casRows();
  /** Kjerneknappen `name` er valgt i kolonnen. */
  const chosen = (name) =>
    t.until(async () => (await button(name).getAttribute("aria-pressed")) === "true", name);

  it("«Alle verktøy» har Geometris og Grafs verktøy, og et festet verktøy står i kolonnen", async () => {
    await button("Alle verktøy").click();
    const dialog = allTools();
    await dialog.waitFor();
    for (const name of [
      "Punkt på objekt",
      "Skjæringspunkt",
      "Glider",
      "Tekst",
      "Linje",
      "Midtpunkt",
      "Avstand",
    ]) {
      assert.equal(await dialog.getByRole("button", { name, exact: true }).count(), 1, name);
    }
    await dialog.getByRole("button", { name: "Fest Linje i kolonnen", exact: true }).click();
    await button("Linje").waitFor();
    // Løsnes igjen, så valget ikke følger med til de andre testene i nettleseren.
    await dialog.getByRole("button", { name: "Løsne Linje i kolonnen", exact: true }).click();
    await t.until(async () => (await button("Linje").count()) === 0, "Linje er løsnet");
    await dialog.getByRole("button", { name: "Lukk", exact: true }).click();
    await dialog.waitFor({ state: "detached" });
  });

  it("et verktøy valgt fra «Alle verktøy» står under «Sist brukt» og gir en rad", async () => {
    assert.equal(await t.casConstruct("Linje", [-2, 1], [3, 2]), 1, "raden fra linjeverktøyet");
    assert.match((await rows())[0].input, /Linje/);
    await button("Linje").waitFor();
    assert.equal(await button("Linje").getAttribute("aria-pressed"), "true");
  });

  it("punkt, avstand og glider gir hver sin rad", async () => {
    assert.equal(await t.casConstruct("Punkt", [1, 1]), 1, "raden fra punktet");
    assert.equal(await t.casConstruct("Punkt", [4, 1]), 2, "raden fra punkt nr. 2");
    assert.equal(await t.casConstruct("Avstand", [1, 1], [4, 1]), 3, "raden fra avstanden");
    assert.equal(await t.casConstruct("Glider", [-3, -3]), 4, "raden fra glideren");
  });

  it("varianter kan velges fra kjerneknappen, også de som ennå ikke gir rad", async () => {
    await button("Linjestykke").click();
    const menu = t.page.getByRole("menu", { name: "Linjestykke" });
    await menu.getByRole("menuitemradio", { name: "Linjestykke med lengde" }).click();
    await menu.waitFor({ state: "detached" });
    await chosen("Linjestykke");
    // Knappen husker varianten: menyen viser den som valgt neste gang.
    await button("Linjestykke").click();
    const again = t.page.getByRole("menu", { name: "Linjestykke" });
    assert.equal(
      await again
        .getByRole("menuitemradio", { name: "Linjestykke med lengde" })
        .getAttribute("aria-checked"),
      "true",
    );
    await t.page.keyboard.press("Escape");
    await again.waitFor({ state: "detached" });
  });

  it("tastene 1–6 velger kjerneverktøy, men sifre i CAS-feltet er tekst", async () => {
    await t.page.locator(".graphics canvas").first().focus();
    await t.page.keyboard.press("5");
    await chosen("Sirkel");
    await t.page.keyboard.press("2");
    await chosen("Punkt");
    await t.casField(1).focus();
    await t.page.keyboard.press("3");
    assert.equal(await t.casField(1).inputValue(), "3");
    assert.equal(
      await button("Punkt").getAttribute("aria-pressed"),
      "true",
      "verktøyet er uendret",
    );
    assert.equal(await button("Linjestykke").getAttribute("aria-pressed"), "false");
  });

  it("Steg for steg åpnes i CAS-panelet, og tilbakepilen gir loggen igjen", async () => {
    await t.casConstruct("Punkt", [1, 1]);
    await t.casField(2).fill("1 +");
    const header = t.page.locator("#panel-cas .panelhode");
    await header.getByRole("button", { name: "Steg for steg", exact: true }).click();
    await header.locator("h2", { hasText: /^Steg for steg$/ }).waitFor();
    await t.page.locator(".protocol-table").waitFor();
    assert.equal(await t.page.locator(".cas-panel").isVisible(), false, "loggen er skjult");
    await header.getByRole("button", { name: "Tilbake til CAS", exact: true }).click();
    await t.page.locator(".cas-panel").waitFor();
    assert.equal(await t.casField(2).inputValue(), "1 +", "utkastet står der fortsatt");
  });
});
