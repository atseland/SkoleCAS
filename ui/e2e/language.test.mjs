// Et språkbytte gjelder også det som alt står på skjermen: varsler, tittelen og det motoren har
// svart tidligere.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

const CONDITIONAL = "Løs(a x^2 = 1; x)";

describe("Språkbytte", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const language = async (id) => {
    await t.page.locator(".topbar select").selectOption(id);
    await t.idle();
  };
  const button = (name) => t.page.getByRole("button", { name, exact: true }).first();
  const casAnswers = async () => (await t.rpc("cas_rows")).map((r) => r.output?.text ?? "");

  async function enter(field, text) {
    await t.idle();
    await field.fill(text);
    await t.idle();
    await field.press("Enter");
    await t.idle();
  }

  it("oversetter et varsel som står framme, og navnet på dokumentet", async () => {
    await t.rpc("test_set_dialog_path", { name: "finnes-ikke.skcas" });
    await t.page.keyboard.press("Control+o");
    const notice = t.page.getByRole("alert");
    await notice.getByText(/^Kunne ikke åpne: Kunne ikke lese eller skrive/).waitFor();
    const title = t.page.locator(".topbar").getByText("Uten navn", { exact: true });
    await title.waitFor();

    await language("en");
    await notice.getByText(/^Could not open: Could not read or write/).waitFor();
    await t.page.locator(".topbar").getByText("Untitled", { exact: true }).waitFor();
    await language("nn");
    await notice.getByText(/^Kunne ikkje opne: Kunne ikkje lese eller skrive/).waitFor();
    await t.page.locator(".topbar").getByText("Utan namn", { exact: true }).waitFor();
  });

  it("skriver tidligere CAS-svar på det nye språket, også etter angring", async () => {
    await t.app("CAS");
    const field = (row) => t.page.getByRole("combobox", { name: `CAS-inntasting for rad ${row}` });
    await enter(field(1), CONDITIONAL);
    await t.until(async () => (await casAnswers())[0]?.includes(" når "), "det betingede svaret");
    await enter(field(2), "1 + 1");
    // Formelen slik den er satt: KaTeX tegner «å» som a med ring, så kilden leses.
    const source = t.page.locator(".cas-row").first().locator("output annotation");
    const shown = (word) =>
      source.filter({ hasText: `\\text{${word} }` }).first().waitFor({ state: "attached" });
    await shown("gjelder når");

    await language("en");
    await shown("applies when");
    assert.equal(await source.filter({ hasText: "når" }).count(), 0);
    await t.press(button("Undo"));
    await t.until(async () => (await casAnswers()).filter(Boolean).length === 1, "angringen");
    assert.match((await casAnswers())[0], / when /);
    await shown("applies when");
  });

  it("skriver historikken i kalkulatoren på det nye språket", async () => {
    await t.app("Kalkulator");
    await enter(t.page.getByRole("combobox", { name: "Regnestykke" }), CONDITIONAL);
    const answer = t.page.locator(".calc-row output").first();
    await answer.waitFor();
    const exact = () => answer.getAttribute("data-exact");
    assert.match(await exact(), / når /);

    await language("en");
    assert.match(await exact(), / when /);
    await answer.locator(".katex-html").filter({ hasText: "when" }).first().waitFor();
    await language("nb");
    assert.match(await exact(), / når /);
  });
});
