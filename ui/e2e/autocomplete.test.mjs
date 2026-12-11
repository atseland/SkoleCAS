// Autoforslag, parameterhint og kommandohjelp.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("Autoforslag og kommandohjelp i nettleseren", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const combo = (name) => t.page.getByRole("combobox", { name, exact: true });
  /** Inntastingen nederst i CAS-loggen. */
  const input = () => t.field();
  const list = () => t.page.getByRole("listbox", { name: "Forslag" });
  const options = () => list().getByRole("option");
  const activeParam = () => t.page.locator("[data-active-param]");
  const help = () => t.page.getByRole("dialog", { name: "Kommandohjelp" });
  const selection = (field) =>
    field.evaluate((f) => f.value.slice(f.selectionStart, f.selectionEnd));
  const value = (field, wanted) =>
    t.until(async () => (await field.inputValue()) === wanted, `feltet «${wanted}»`);
  const selected = (field, wanted) =>
    t.until(async () => (await selection(field)) === wanted, `merkingen «${wanted}»`);
  const param = (wanted) =>
    t.until(
      async () =>
        (await activeParam().count()) === 1 && (await activeParam().textContent()) === wanted,
      `parameteren ${wanted}`,
    );

  /**
   * Skriv tegn for tegn og vent til forslagene for hele teksten er hentet. På en travel maskin kan
   * det komme en liste for en del av teksten underveis, og den tar ingen taster.
   */
  async function write(field, text) {
    await t.idle();
    await field.pressSequentially(text);
    await t.idle();
  }

  /** Skriv og vent på listen. */
  async function suggest(field, text) {
    await write(field, text);
    await options().first().waitFor();
  }

  it("foreslår Løs, setter inn signaturen, og Tab går til neste plassholder", async () => {
    await suggest(input(), "Lø");
    const first = options().first();
    assert.match(await first.textContent(), /Løs\( <Likning>; <Variabel> \)/);
    assert.equal(await input().getAttribute("aria-expanded"), "true");
    assert.equal(await input().getAttribute("aria-controls"), await list().getAttribute("id"));
    assert.equal(
      await input().getAttribute("aria-activedescendant"),
      await first.getAttribute("id"),
    );
    assert.equal(await first.getAttribute("aria-selected"), "true");
    assert.match(await t.page.locator("[data-completion-status]").textContent(), /^\d+ forslag/);

    await input().press("Enter");
    await value(input(), "Løs(<Likning>; <Variabel>)");
    await selected(input(), "<Likning>");
    assert.equal(await input().getAttribute("aria-expanded"), "false");
    assert.equal((await t.objects()).length, 0, "Enter valgte forslaget uten å sende inn");
    await param("<Likning>");

    await write(input(), "x^2 = 4");
    await input().press("Tab");
    await selected(input(), "<Variabel>");
    await param("<Variabel>");
    await write(input(), "x");
    await input().press("Enter");
    await value(input(), "");
    // I CAS blir løsningen en rad, ikke et objekt.
    await t.until(async () => (await t.casAnswer(1)) === "x = -2 ∨ x = 2", "løsningen på rad 1");
  });

  it("velger med piltastene, lukker med Escape og slipper Tab ut av feltet", async () => {
    await suggest(input(), "Mi");
    await input().press("ArrowDown");
    const second = await options().nth(1).getAttribute("id");
    assert.equal(await input().getAttribute("aria-activedescendant"), second);
    await input().press("ArrowUp");
    await input().press("ArrowUp");
    const last = await options().last().getAttribute("id");
    assert.equal(await input().getAttribute("aria-activedescendant"), last);
    await input().press("Escape");
    await list().waitFor({ state: "hidden" });
    assert.equal(await input().inputValue(), "Mi");
    assert.equal(await input().getAttribute("aria-activedescendant"), null);

    // Tab setter også inn; uten flere plassholdere går den videre.
    await input().fill("");
    await suggest(input(), "sqr");
    await input().press("Tab");
    await value(input(), "sqrt(<Tall>)");
    await write(input(), "16");
    await input().press("Tab");
    assert.equal(await input().evaluate((f) => f === document.activeElement), false);
  });

  it("viser parameterhint og hele listen når den blir bedt om", async () => {
    await write(input(), "Løs(x^2 = 4, ");
    await param("<Variabel>");
    // CAS-feltet beskrives også av tastaturhjelpen (`cas-keys`); hintet kommer i tillegg.
    const describedBy = async () =>
      (await input().getAttribute("aria-describedby"))?.split(" ") ?? [];
    assert.ok((await describedBy()).includes("completion-hint"));
    await input().press("Escape");
    await activeParam().waitFor({ state: "detached" });
    assert.ok(!(await describedBy()).includes("completion-hint"));

    await input().fill("");
    await t.type("radien := 3");
    await input().press("Control+Space");
    await options().first().waitFor();
    assert.match(await options().first().textContent(), /radien/);
    await input().press("Escape");
    await suggest(input(), "2 radi");
    await input().press("Enter");
    await value(input(), "2 radien");
  });

  it("lar ferdig skrevne linjer sendes inn med Enter", async () => {
    await write(input(), "k = 2 pi");
    await list().waitFor({ state: "hidden" });
    await input().press("Enter");
    await value(input(), "");
    // Et tall blir ikke objekt i CAS; raden definerer navnet.
    await t.until(async () => (await t.casRows())[0]?.defines === "k", "raden som definerer k");
  });

  it("virker i CAS-radene, kalkulatoren og formellinjen", async () => {
    await t.app("2D");
    const row = combo("CAS-inntasting for rad 1");
    await suggest(row, "Fakt");
    await row.press("Enter");
    await selected(row, "<Uttrykk>");
    await write(row, "x^2 - 9");
    await row.press("Enter");
    await t.until(
      async () => (await t.rpc("cas_rows"))[0]?.output?.text === "(x - 3)*(x + 3)",
      "faktoriseringen",
    );

    await t.app("Kalkulator");
    const calc = combo("Regnestykke");
    await suggest(calc, "sqr");
    await calc.press("Enter");
    await write(calc, "16");
    await calc.press("Enter");
    await t.page.locator('.calc-row output[data-exact="4"]').waitFor();

    await t.show("Regneark");
    const formula = combo("Formellinje");
    await formula.click();
    await write(formula, "Snit");
    await list().waitFor({ state: "hidden" });
    await formula.fill("");
    await suggest(formula, "=Snit");
    await formula.press("Enter");
    await selected(formula, "<Område>");
    await write(formula, "2, 4");
    await formula.press("Enter");
    await t.until(
      async () => (await t.page.locator('[data-cell="A1"]').textContent()) === "3",
      "snittet i A1",
    );
  });

  it("åpner hjelpen for kommandoen under markøren med F1", async () => {
    await input().fill("Sirkel(A, B)");
    await input().evaluate((f) => f.setSelectionRange(2, 2));
    await input().press("F1");
    await help().getByRole("heading", { name: "Sirkel", level: 3 }).last().waitFor();
    await t.page.keyboard.press("Escape");
    await help().waitFor({ state: "detached" });
    assert.equal(await input().evaluate((f) => f === document.activeElement), true);
    assert.equal(await input().inputValue(), "Sirkel(A, B)");
  });

  it("finner Nullpunkt i hjelpen, og eksempelet kan regnes ut", async () => {
    // Brukerens f skal ikke overskrives av eksempelet.
    await t.type("f(x) = x + 100");
    await t.menu("Hjelp og hurtigtaster", { exact: false });
    await help().getByRole("searchbox", { name: "Søk i kommandoer" }).fill("Nullpunkt");
    // Treffene velger selv det beste når de kommer; da skal de være kommet før det velges for hånd.
    await t.idle();
    const commands = help().getByRole("list", { name: "Kommandoer" });
    await commands.getByRole("button", { name: "Nullpunkt", exact: true }).click();
    await help().getByRole("heading", { name: "Nullpunkt", level: 3 }).waitFor();
    await help()
      .getByRole("button", { name: "Sett inn eksempelet Nullpunkt(f)", exact: true })
      .click();
    await help().waitFor({ state: "detached" });
    await value(input(), "Nullpunkt(f_1)");
    await input().press("Enter");
    await value(input(), "");
    assert.equal(await t.page.getByRole("alert").count(), 0);
    const all = await t.objects();
    assert.equal(all.find((o) => o.name === "f").text, "f(x) = x + 100");
    assert.deepEqual(
      all.filter((o) => o.kind === "point").map((o) => o.decimalValue.text),
      ["(-2, 0)", "(2, 0)"],
    );
  });

  it("viser det som brukes mest øverst i hjelpen og konstantene for seg", async () => {
    await t.menu("Hjelp og hurtigtaster", { exact: false });
    const commands = help().getByRole("list", { name: "Kommandoer" });
    await commands.getByRole("button").first().waitFor();
    await t.idle();
    /** Overskriftene i listen, hver med navnene under. */
    const sections = () =>
      commands.locator("li").evaluateAll((items) => {
        const found = [];
        for (const item of items) {
          const heading = item.querySelector("h3")?.textContent;
          if (heading || found.length === 0) found.push([heading ?? "", []]);
          found.at(-1)[1].push(item.querySelector("button").textContent);
        }
        return found;
      });
    const all = await sections();
    const [heading, common] = all[0];
    assert.equal(heading, "Mye brukt");
    assert.deepEqual(common.slice(0, 4), ["Løs", "Forenkle", "Utvid", "Faktoriser"]);
    assert.deepEqual(all.at(-1), ["Konstanter", ["e", "i", "inf", "pi"]]);
    // Hver kommando står ett sted.
    const names = all.flatMap(([, found]) => found);
    assert.equal(names.filter((n) => n === "Løs").length, 1);
    // Valget av en kategori viser den alfabetisk, med konstantene til slutt.
    await help().getByRole("combobox", { name: "Kategori" }).selectOption("algebra");
    await t.until(async () => (await sections())[0][1][0] === "Delbrøk", "algebra");
    const algebra = await sections();
    assert.deepEqual(
      algebra.map(([h]) => h),
      ["", "Konstanter"],
    );
    await t.page.keyboard.press("Escape");
    await help().waitFor({ state: "detached" });
    await t.language("en");
    await t.idle();
    await t.menu("Help and keyboard shortcuts", { exact: false });
    const english = t.page.getByRole("dialog", { name: "Command help" });
    await english.getByRole("heading", { name: "Frequently used" }).waitFor();
    await english.getByRole("heading", { name: "Constants" }).waitFor();
  });

  it("setter eksempler inn i feltet hjelpen ble åpnet fra", async () => {
    await t.app("2D");
    const row = combo("CAS-inntasting for rad 1");
    await row.fill("Utvid");
    await row.press("F1");
    await help().getByRole("button", { name: "Sett inn eksempelet Utvid((x + 2)^3)" }).click();
    await value(row, "Utvid((x + 2)^3)");
    await row.press("Enter");
    await t.until(
      async () => (await t.rpc("cas_rows"))[0]?.output?.text === "x^3 + 6*x^2 + 12*x + 8",
      "utregningen",
    );
  });
});
