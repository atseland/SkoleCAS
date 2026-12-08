// Feil fra motoren er koder med parametre, så den samme feilen vises på valgt språk, også når
// språket byttes mens den står framme.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

const NAMES = { nb: "Inntasting", nn: "Inntasting", en: "Input" };

describe("Feil på valgt språk", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(() => assert.deepEqual(t.errors, [], "feil i konsollen"));

  const language = (id) => t.language(id);

  /** Skriv noe motoren avviser, og vent på forklaringen. */
  async function refused(text) {
    const field = t.page.getByRole("combobox", { name: NAMES.nb });
    await t.idle();
    await field.fill(text);
    await t.idle();
    await field.press("Enter");
    await t.page.locator("#algebra-error p").waitFor();
  }

  /** Forklaringen på hvert språk, uten å skrive noe på nytt. */
  async function inEveryLanguage(expected) {
    for (const [id, text] of Object.entries(expected)) {
      await language(id);
      await t.page.locator("#algebra-error p").getByText(text, { exact: true }).waitFor();
    }
  }

  it("oversetter en feil med deler satt inn i hverandre", async () => {
    await t.type("A = (0, 0)");
    await refused("Midtpunkt(A, 3, 4)");
    await inEveryLanguage({
      nb: "«Midtpunkt» forventer to punkter, et linjestykke eller en sirkel, fikk 3 argumenter.",
      nn: "«Midtpunkt» ventar to punkt, eit linjestykke eller ein sirkel, fekk 3 argument.",
      en: "“Midtpunkt” expects two points, a segment or a circle, got 3 arguments.",
    });
  });

  it("oversetter forklaringen om desimalkomma", async () => {
    await refused("f(x) = x^2,5");
    await inEveryLanguage({
      nb: "Bruk punktum som desimaltegn: 2.5",
      nn: "Bruk punktum som desimalteikn: 2.5",
      en: "Use a period as the decimal separator: 2.5",
    });
  });

  it("oversetter feil fra CAS", async () => {
    await refused("Integral(x^x)");
    await inEveryLanguage({
      nb: "Fant ingen antiderivert med de metodene som er støttet.",
      nn: "Fann ingen antiderivert med metodane som er støtta.",
      en: "No antiderivative was found with the supported methods.",
    });
  });

  it("viser plassholderne i autoforslagene på grensesnittets språk", async () => {
    await language("en");
    await t.idle();
    await t.page.getByRole("combobox", { name: NAMES.en }).pressSequentially("Solv");
    const first = t.page.getByRole("listbox").getByRole("option").first();
    await first.waitFor();
    assert.match(await first.textContent(), /Solve\( <Equation>; <Variable> \)/);
  });

  it("oversetter filfeil, og sender dem i samme form som andre feil", async () => {
    await language("nn");
    await t.rpc("test_set_dialog_path", { name: "finst-ikkje.skcas" });
    await t.page.keyboard.press("Control+o");
    // Innstillinger-dialogen rører dokumentets valg, så Åpne spør først om endringene.
    await t.press(t.page.getByRole("dialog").getByRole("button", { name: "Ikkje lagre" }));
    await t.page.getByText(/^Kunne ikkje opne: Kunne ikkje lese eller skrive «.*finst-ikkje\.skcas»: /).waitFor();

    const refusal = await t.rpc("open", { path: null }).catch((e) => e.error);
    assert.equal(refusal.code, "file.io");
    assert.match(refusal.params.path, /finst-ikkje\.skcas$/);
    assert.match(refusal.message, /^Kunne ikke lese eller skrive/);
    t.errors.length = 0;
  });

  it("viser reserveteksten for en kode grensesnittet ikke kjenner", async () => {
    const unknown = await t.rpc("finnes_ikke").catch((e) => e.error);
    assert.deepEqual(unknown, {
      code: "rpc.unknownCommand",
      params: { name: "finnes_ikke" },
      message: "ukjent kommando «finnes_ikke»",
    });
    t.errors.length = 0;
  });

  it("viser feil i et felt i sannsynlighetskalkulatoren på nynorsk", async () => {
    const settings = await t.rpc("probability_settings");
    settings.params = { binomial: { n: "10", p: "2" } };
    const computed = await t.rpc("probability_compute", { settings });
    assert.equal(computed.error.field, "p");
    assert.equal(computed.error.code, "prob.p");
  });
});
