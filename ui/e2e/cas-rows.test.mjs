// Radfunksjonene i CAS-flaten (spor 1R): det eleven kunne gjøre med et objekt i Utforsk, gjøres fra
// raden som eier objektet: glider, egenskaper, nytt navn, dupliser, analyse og verditabell.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("CAS-radene eier objektene sine", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const outputs = async () => (await t.casRows()).map((r) => r.output?.text);
  const expect = (wanted, what) =>
    t.until(async () => JSON.stringify(await outputs()) === JSON.stringify(wanted), what);
  const functions = async () =>
    (await t.objects()).filter((o) => o.kind === "function").map((o) => o.name);

  it("viser glideren under raden som definerer den, og glideren styrer objektet", async () => {
    const row = await t.casType("a := 2");
    // Uten objekt i grafikken er det ingen glider.
    assert.equal(await t.casLine(row).getByRole("slider").count(), 0);
    await t.casShow(row);
    const slider = t.casLine(row).getByRole("slider", { name: "Glider a" });
    await slider.waitFor();
    // Glideren gir raden én lav linje (32 px) i tillegg til inntasting og svar.
    const box = await t.casLine(row).boundingBox();
    assert.ok(box.height <= 110, `raden med glider er ${box.height} px høy`);
    await slider.fill("3");
    await t.until(async () => (await t.named("a")).text === "a = 3", "objektet følger glideren");
  });

  it("regner radene som bruker glideren på nytt når den dras", async () => {
    const row = await t.casType("a := 2");
    await t.casShow(row);
    const slider = t.casLine(row).getByRole("slider", { name: "Glider a" });
    await slider.waitFor();
    await t.casType("a^2");
    await expect(["a = 2", "4"], "før glideren dras");
    await slider.fill("3");
    await expect(["a = 3", "9"], "etter glideren");
  });

  it("åpner egenskapene til objektet fra raden og endrer strektykkelsen", async () => {
    const row = await t.casType("f(x) = x^2");
    await t.until(async () => (await t.casRows())[row - 1]?.shown, "funksjonen vises");
    // Rader uten objekt har ingen egenskaper.
    const plain = await t.casType("1 + 1");
    assert.equal(
      await t
        .casLine(plain)
        .getByRole("button", { name: /^Egenskaper/ })
        .count(),
      0,
    );
    const box = await t.casProperties(row);
    assert.match(await box.getAttribute("aria-label"), /^Egenskaper for f/);
    await box.getByRole("tab", { name: "Utseende" }).click();
    const width = box.getByRole("slider", { name: "Strektykkelse" });
    await width.fill("6");
    await box.getByRole("button", { name: "Ferdig", exact: true }).click();
    await box.waitFor({ state: "detached" });
    await t.until(async () => (await t.named("f")).lineWidth === 6, "strektykkelsen");
  });

  it("gir objektet nytt navn og dupliserer det fra radens meny", async () => {
    const row = await t.casType("f(x) = x^2");
    await t.until(async () => (await t.casRows())[row - 1]?.shown, "funksjonen vises");
    await t.casMenuItem(row, "Dupliser");
    await t.until(async () => (await functions()).length === 2, "kopien");
    // Kopien står som en egen rad (0R R1), synlig i listen.
    await t.page.locator(".cas-row").nth(row).waitFor();
    assert.equal((await t.casRows())[row]?.shown, true);
    await t.casMenuItem(row, "Gi nytt navn …");
    const dialog = t.page.getByRole("dialog", { name: "Gi f nytt navn" });
    await dialog.getByRole("textbox", { name: "Nytt navn" }).fill("p");
    await dialog.getByRole("button", { name: "Gi nytt navn", exact: true }).click();
    await t.closed(dialog);
    await t.until(async () => (await functions()).includes("p"), "det nye navnet");
    // Raden skrives om med det nye navnet (0R R4).
    await t.until(
      async () => (await t.casRows())[row - 1]?.input.startsWith("p(x)"),
      "raden får navnet",
    );
  });

  it("finner topp- og bunnpunkt fra radens meny", async () => {
    const row = await t.casType("f(x) = x^2 - 2x");
    await t.until(async () => (await t.casRows())[row - 1]?.shown, "funksjonen vises");
    await t.casAnalyse(row, "Topp- og bunnpunkt");
    await t.until(
      async () => (await t.objects()).some((o) => o.kind === "point" && o.extremum === "min"),
      "bunnpunktet",
    );
    // Regnevalgene står fortsatt i menyen på en funksjonsrad.
    const menu = await t.casMenu(row);
    await menu.getByRole("menuitem", { name: "Deriver", exact: true }).waitFor();
    await t.page.keyboard.press("Escape");
  });

  it("sier fra når søket bare var numerisk i et intervall", async () => {
    const row = await t.casType("g(x) = sin(x) + x/1000");
    await t.until(async () => (await t.casRows())[row - 1]?.shown, "funksjonen vises");
    await t.casAnalyse(row, "Nullpunkter");
    await t.page.getByText(/Søkte numerisk fra x = -?[\d.]+ til x = [\d.]+/).waitFor();
  });

  it("viser verditabellen under funksjonsraden og lukker den igjen", async () => {
    await t.casType("f(x) = 2x + 1");
    const line = await t.casView("Verditabell");
    const table = line.getByRole("table", { name: "Verditabell" });
    await table.waitFor();
    assert.equal(await table.getByRole("columnheader").nth(1).textContent(), "f(x)");
    // Bare funksjonen i raden, uten valg av funksjoner.
    assert.equal(await line.getByRole("checkbox").count(), 0);
    await line.getByRole("button", { name: "Lukk verditabellen for f" }).click();
    await table.waitFor({ state: "detached" });
  });

  it("en figurrad har egenskaper og en meny med bare objektvalgene", async () => {
    const row = await t.casConstruct("Sirkel", [0, 0], [2, 0]);
    await t.until(async () => (await t.casRows())[row - 1]?.shown, "sirkelen vises");
    await t
      .casLine(row)
      .getByRole("button", { name: `Egenskaper for rad ${row}` })
      .waitFor();
    const menu = await t.casMenu(row);
    const items = await menu.getByRole("menuitem").allTextContents();
    assert.ok(items.includes("Egenskaper …"), items.join(", "));
    assert.ok(!items.includes("Eksakt =") && !items.includes("Deriver"), items.join(", "));
    // Under raden står bare «Flere»; Løs og Faktoriser gir ikke mening for en sirkel.
    const steps = t.page.getByRole("group", { name: `Neste steg for rad ${row}`, exact: true });
    assert.deepEqual(await steps.getByRole("button").allTextContents(), ["Flere"]);
    await t.page.keyboard.press("Escape");
  });

  it("raden fra glider-verktøyet viser glideren", async () => {
    const row = await t.casConstruct("Glider", [-3, -3]);
    await t
      .casLine(row)
      .getByRole("slider", { name: /^Glider / })
      .waitFor();
  });

  /** Verdien grafen til `name` har i `x`, fra objektet (verditabellen), ikke fra raden. */
  const graphAt = async (name, x) => {
    const id = (await t.named(name)).id;
    const reply = await t.rpc("table_values", { ids: [id], start: x, end: x, step: 1 });
    return reply.table.rows[0].values[0];
  };

  // R-c (brukerens valg 2026-12-09, Q10): endrer eleven en rad, regnes radene under på nytt, og
  // grafen følger svaret.
  it("regner radene under på nytt når en rad endres", async () => {
    await t.casTypeAll("f(x) := x^2", "g(x) := f(x) + 1");
    await expect(["f(x) = x^2", "g(x) = x^2 + 1"], "g med f");
    await t.casEnter(1, "f(x) := x^2 + 3");
    await expect(["f(x) = x^2 + 3", "g(x) = x^2 + 4"], "g med den nye f");
    assert.equal(await graphAt("g", 2), "8");
  });

  // R-a: ett navn har én definisjon; raden som definerer det på nytt, får feilen og en knapp.
  it("avviser en ny definisjon av a og lar p følge den første", async () => {
    await t.casTypeAll("a := 3", "p(x) := a x^2");
    const row = await t.casType("a := 5", { rejected: true });
    await t.casLine(row).getByText("a er alt definert i rad 1.").waitFor();
    await t.casLine(row).getByRole("button", { name: "Gå til rad 1" }).waitFor();
    assert.equal(await graphAt("p", 1), "3");
    assert.equal((await t.casRows())[0].output.text, "a = 3");
  });

  // R2: definisjonen står med glideren som symbol, og det som regner med verdien, følger glideren.
  it("viser glideren som symbol i definisjonen og regner med verdien", async () => {
    await t.casTypeWithSliders("f(x) := a x^3");
    const owner = (await t.casRows()).findIndex((r) => r.defines === "a") + 1;
    assert.ok(owner > 0, "raden som eier glideren");
    const row = await t.casType("f(2)");
    const at = async () => (await t.casRows())[row - 1].output?.text;
    // Gliderraden står over raden som spurte (H1), så definisjonen er rad 2.
    assert.equal(owner, 1);
    assert.equal((await t.casRows())[1].output.text, "f(x) = a*x^3");
    const slider = t.casLine(owner).getByRole("slider", { name: "Glider a" });
    await slider.fill("2");
    await t.until(async () => (await at()) === "16", "f(2) med a = 2");
    assert.equal((await t.casRows())[1].output.text, "f(x) = a*x^3");
    assert.equal(await graphAt("f", 2), "16");
  });

  // H1: gliderne står over raden som spurte, så raden svarer med glideren og grafen stemmer.
  it("setter gliderradene over raden som spurte, og angre tar dem bort", async () => {
    await t.casTypeWithSliders("g(x) := m x + 1");
    const rows = await t.casRows();
    assert.deepEqual(
      rows.map((r) => r.defines),
      ["m", "g"],
    );
    assert.ok(!rows[1].error, "definisjonen ser glideren");
    const row = await t.casType("g(2)");
    const slider = t.casLine(1).getByRole("slider", { name: "Glider m" });
    await slider.fill("3");
    await t.until(async () => (await t.casRows())[row - 1].output?.text === "7", "g(2) med m = 3");
    assert.equal(await graphAt("g", 2), "7");
    // Angre tilbake til før «Lag glidere»: gliderraden er borte, og raden spør igjen.
    for (let i = 0; i < 6 && (await t.casRows()).length > 1; i++) await t.rpc("undo");
    const back = await t.casRows();
    assert.equal(back.length, 1);
    assert.deepEqual(back[0].undefinedNames, ["m"]);
  });

  // H2: `f(x) = 2` med f definert over er en likning med den definerte f, ikke en ny definisjon.
  it("leser f(x) = 2 som likning når f er definert over", async () => {
    await t.casType("f(x) := x");
    const row = await t.casType("f(x) = 2");
    const line = (await t.casRows())[row - 1];
    assert.equal(line.definedIn, 1);
    assert.ok(!line.interpretation, "ingen «Definer»-valg");
    assert.equal(line.output?.text, "x = 2");
    await t
      .casLine(row)
      .getByText(/f er definert i rad 1/)
      .waitFor();
  });

  // R3: en kule og et plan svarer med likningen, som en sirkel.
  it("svarer med likningen til en kule og et plan", async () => {
    // Rommet er egen flate: kule og plan skrives i 3D-fanen.
    await t.app("3D");
    await t.show("CAS");
    await t.casTypeAll("k := Kule((0, 0, 0), 2)", "p := Plan((0, 0, 1), (1, 0, 1), (0, 1, 1))");
    await expect(["x^2 + y^2 + z^2 = 4", "z = 1"], "likningene");
  });

  it("CAS-hjelperne finner raden etter inntastingen, og åpner Steg for steg", async () => {
    await t.casView("Steg for steg");
    await t.casView("CAS");
    await t.casType("f(x) = x^2");
    const line = await t.casRowFor("f(x) = x^2");
    await line.getByRole("button", { name: "Egenskaper for rad 1" }).waitFor();
    const box = await t.casProperties("f(x) = x^2");
    await box.getByRole("button", { name: "Ferdig", exact: true }).click();
  });
});
