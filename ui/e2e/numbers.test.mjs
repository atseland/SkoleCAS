// Tall, vinkler og resultatform: samme regler i alle delappene.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("Tall og vinkler i alle delapper", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const HELP = (number) => `Bruk punktum som desimaltegn: ${number}`;

  const enter = async (field, text) => {
    await t.idle();
    await field.fill(text);
    // Forslagslisten kommer etter en kort pause, og tar da Enter.
    await t.idle();
    await field.press("Enter");
    await t.idle();
  };
  const algebra = () => t.page.getByRole("combobox", { name: "Inntasting" });
  const cas = (row) => t.page.getByRole("combobox", { name: `CAS-inntasting for rad ${row}` });
  const calculator = () => t.page.getByRole("combobox", { name: "Regnestykke" });
  const probability = () => t.page.getByRole("region", { name: "Sannsynlighet", exact: true });
  const sheet = async () => {
    await t.idle();
    const button = t.page
      .getByRole("navigation", { name: "Paneler" })
      .getByRole("button", { name: "Regneark" });
    if ((await button.getAttribute("aria-pressed")) !== "true") await button.click();
    await t.page.locator('[data-cell="A1"]').waitFor();
    await t.idle();
  };
  /** Tegnene foran resultatlinjene i `scope`. */
  const signs = (scope) =>
    scope.locator(".result-line").evaluateAll((all) => all.map((e) => e.dataset.sign));

  it("forklarer desimalkomma i Graf, CAS, Kalkulator, Sannsynlighet og Regneark", async () => {
    await enter(algebra(), "f(x) = 100*1,03^x");
    await t.page.getByRole("alert").getByText(HELP("1.03")).waitFor();
    assert.equal((await t.objects()).length, 0);

    await t.app("CAS");
    await enter(cas(1), "2,5*4");
    await t.page.getByText(HELP("2.5")).waitFor();

    await t.app("Kalkulator");
    await enter(calculator(), "2,5*4");
    await t.page.getByRole("alert").getByText(HELP("2.5")).waitFor();

    await t.app("Sannsynlighet");
    await probability().locator(".probability-value output").waitFor();
    await enter(probability().getByRole("textbox", { name: "p", exact: true }), "0,3");
    await probability().getByRole("alert").getByText(HELP("0.3")).waitFor();

    await t.app("Graf");
    await sheet();
    await enter(t.page.getByRole("combobox", { name: "Formellinje" }), "2,5");
    await t.page.getByText(HELP("2.5")).waitFor();
    assert.equal(await t.rpc("sheet_copy", { range: "A1", inputs: false }), "");
  });

  it("viser 1000·1.03^10 både eksakt og som desimaltall", async () => {
    await t.type("a = 1000*1.03^10");
    const row = t.page.locator("[data-row]").first();
    await t.until(async () => (await signs(row)).join() === "equals,approx", "to linjer i algebra");
    assert.equal((await t.named("a")).result[1].value.text, "1343.916379");

    await t.app("CAS");
    await enter(cas(1), "1000*1.03^10");
    const first = t.page.locator(".cas-row").first();
    // Brukerens valg 2026-12-07: en CAS-rad med desimaltall svarer med desimaltall.
    await t.until(async () => (await signs(first)).join() === "approx", "desimalsvar i CAS");

    await t.app("Kalkulator");
    await enter(calculator(), "1000*1.03^10");
    const answer = t.page.locator(".calc-row").first();
    await t.until(async () => (await signs(answer)).join() === "equals,approx", "to linjer");
  });

  it("har én vinkelenhet, synlig og byttbar i alle delappene", async () => {
    const badge = (unit) =>
      t.page.getByRole("button", { name: new RegExp(`vinkelenhet: ${unit}\\.`) });
    await t.type("b = sin(30)");
    await t.press(badge("radianer"));
    await badge("grader").waitFor();
    await t.until(async () => (await t.named("b")).decimalValue?.text === "0.5", "grader i Graf");

    await t.app("CAS");
    await badge("grader").waitFor();
    await enter(cas(1), "sin(30)");
    await t.until(async () => (await t.rpc("cas_rows"))[0]?.output?.text === "1/2", "CAS");

    await t.app("Kalkulator");
    await t.page.getByRole("button", { name: "Grader", exact: true, pressed: true }).waitFor();
    await enter(calculator(), "sin(30)");
    await t.page.locator('output[data-exact="1/2"]').waitFor();
    // Byttet i kalkulatoren gjelder også de andre.
    await t.press(t.page.getByRole("button", { name: "Radianer", exact: true }));
    await t.app("CAS");
    await badge("radianer").waitFor();
    await t.until(async () => (await t.rpc("cas_rows"))[0]?.output?.text !== "1/2", "radianer");

    for (const app of ["Geometri", "3D", "Graf"]) {
      await t.app(app);
      await badge("radianer").first().waitFor();
    }
    await sheet();
    await enter(t.page.getByRole("combobox", { name: "Formellinje" }), "=sin(30)");
    const sheetPanel = t.page.getByRole("region", { name: "Regneark", exact: true });
    await t.press(sheetPanel.getByRole("button", { name: /vinkelenhet:/ }));
    await t.until(
      async () => (await t.rpc("sheet_copy", { range: "A1", inputs: false })) === "0.5",
      "grader i regnearket",
    );
  });

  it("går tilbake til standard vinkelenhet i et nytt dokument, ikke til forrige dokuments", async () => {
    const badge = (unit) =>
      t.page.getByRole("button", { name: new RegExp(`vinkelenhet: ${unit}\\.`) });
    const settings = async () => (await t.rpc("view_state")).settings;
    const app = await t.rpc("app_settings");
    const newDocumentsIn = (angleUnit) =>
      t.rpc("set_app_settings", { settings: { ...app, defaults: { ...app.defaults, angleUnit } } });
    await newDocumentsIn("degrees");
    try {
      // Dokumentet viser vinkler i radianer; byttet til grader husker det.
      await t.rpc("set_settings", { settings: { ...(await settings()), angleUnit: "radians" } });
      await t.reload();
      await t.press(badge("radianer"));
      await badge("grader").waitFor();
      const before = (await t.rpc("document_state")).generation;
      await t.page.keyboard.press("Control+n");
      await t.idle();
      const discard = t.page.getByRole("button", { name: "Ikke lagre" });
      if (await discard.count()) await discard.click();
      await t.until(
        async () => (await t.rpc("document_state")).generation !== before,
        "det nye dokumentet",
      );
      assert.equal((await settings()).angleUnit, "degrees");
      await t.press(badge("grader"));
      await badge("radianer").waitFor();
      assert.equal((await settings()).angleUnit, "standard");
    } finally {
      await newDocumentsIn(app.defaults.angleUnit);
    }
  });
});
