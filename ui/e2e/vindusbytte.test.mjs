// Vindusbytte (alt-tab, Cmd-Tab, klikk i et annet program) sender ikke inn halvferdig inntasting.
// Hendelsene er de som WKWebView ga i den ekte appen (ui/e2e-app/vindusbytte.test.mjs og
// ui/src/windowFocus.ts): `change`, så `blur` på feltet mens det fortsatt er aktivt element, så
// `blur` på `window`; ved retur `focus` på `window` og på feltet.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("Vindusbytte midt i inntastingen", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  /** Eleven bytter til et annet program og kommer tilbake. `clean`: feltets `change`-minne nullstilles, som i WKWebView. */
  const awayAndBack = async ({ back = true } = {}) => {
    await t.idle();
    await t.page.evaluate(() => {
      const field = document.activeElement;
      // Et felt med endret tekst sender `change` før `blur`; nettleseren husker så den nye verdien.
      if (field instanceof HTMLInputElement && field.type === "text") {
        field.dispatchEvent(new Event("change", { bubbles: true }));
        // oxlint-disable-next-line no-self-assign -- med vilje, se under
        field.value = field.value; // nullstiller «verdien før første redigering», som den ekte `change` gjør
      }
      field.dispatchEvent(new FocusEvent("blur"));
      window.dispatchEvent(new FocusEvent("blur"));
    });
    if (back) {
      await t.page.evaluate(() => {
        window.dispatchEvent(new FocusEvent("focus"));
        document.activeElement.dispatchEvent(new FocusEvent("focus"));
      });
    }
    await t.idle();
  };

  describe("regneark", () => {
    const panel = (name) => t.show(name);
    const cell = (name) => t.page.locator(`[data-cell="${name}"]`);
    const editor = () => t.page.locator(".sheet-editor");
    const formula = () => t.page.getByRole("combobox", { name: "Formellinje" });
    const address = () => t.page.getByRole("textbox", { name: "Celle eller område" });
    const copy = (range, inputs = true) => t.rpc("sheet_copy", { range, inputs });
    const open = async () => {
      await t.idle();
      await panel("Regneark");
      await cell("A1").waitFor();
      await t.idle();
    };

    it("cellen beholder halvferdig tekst og sendes inn med Enter", async () => {
      await open();
      await cell("A1").click();
      await t.page.keyboard.type("12+");
      await awayAndBack();
      assert.equal(await copy("A1"), "", "teksten ble sendt inn av vindusbyttet");
      assert.equal(await editor().inputValue(), "12+");
      await t.page.keyboard.type("3");
      await t.page.keyboard.press("Enter");
      await t.until(
        async () => (await copy("A1")) === "=12+3" || (await copy("A1")) === "12+3",
        "innsendt med Enter",
      );
    });

    it("formellinjen beholder teksten, og et klikk i appen sender den inn som før", async () => {
      await open();
      await cell("B2").click();
      await formula().click();
      await formula().fill("7");
      await awayAndBack();
      assert.equal(await copy("B2"), "", "formellinjen ble sendt inn av vindusbyttet");
      assert.equal(await formula().inputValue(), "7");
      await cell("C3").click();
      await t.until(async () => (await copy("B2")) === "7", "klikk i appen sender inn");
    });

    it("adressefeltet beholder det som er skrevet", async () => {
      await open();
      await address().click();
      await address().fill("C5");
      await awayAndBack();
      assert.equal(await address().inputValue(), "C5");
    });

    it("et klikk i et annet felt i appen sender inn cellen som før", async () => {
      await open();
      await cell("A1").click();
      await t.page.keyboard.type("5");
      await address().click();
      await t.until(async () => (await copy("A1")) === "5", "klikk i appen sender inn");
    });
  });

  describe("aksenavn i grafikken", () => {
    const xBox = () => t.page.getByRole("button", { name: /^Navn på x-aksen: / });
    const field = () => t.page.getByRole("textbox", { name: "Navn på x-aksen", exact: true });
    const labels = async () => (await t.rpc("view_state")).settings.graphics.xLabel;

    it("navnet blir stående i boksen og lagres med Enter, ikke av vindusbyttet", async () => {
      await t.idle();
      await xBox().click();
      await field().waitFor();
      await t.page.keyboard.type("tid");
      await awayAndBack();
      assert.equal(await labels(), "", "vindusbyttet lagret navnet");
      await field().waitFor();
      assert.equal(await field().inputValue(), "tid");
      await t.page.keyboard.press("Enter");
      await t.until(async () => (await labels()) === "tid", "Enter lagrer");
    });

    it("et klikk et annet sted i appen lagrer som før", async () => {
      await t.idle();
      await xBox().click();
      await field().waitFor();
      await t.page.keyboard.type("1");
      await t.page.locator("body").click({ position: { x: 5, y: 5 } });
      await t.until(async () => (await labels()) === "1", "blur i appen lagrer");
    });
  });

  describe("sannsynlighet: felt som sender inn med change", () => {
    const panel = () => t.page.getByRole("region", { name: "Sannsynlighet", exact: true });
    const field = (name) => panel().getByRole("textbox", { name, exact: true });
    /** Lagret verdi av n i den valgte fordelingen. */
    const stored = async () => {
      const s = await t.rpc("probability_settings");
      return { n: s.params[s.distribution]?.n };
    };
    const open = async () => {
      await t.app("Sannsynlighet");
      await panel().locator(".probability-value output").waitFor();
      await t.idle();
    };
    /** Teller `change` som når feltet selv. */
    const count = () =>
      t.page.evaluate(() => {
        const field = document.activeElement;
        window.__changes = 0;
        field.addEventListener("change", () => window.__changes++);
      });
    const changes = () => t.page.evaluate(() => window.__changes);

    it("holder teksten uten å sende inn, og sender én gang med Enter", async () => {
      await open();
      const before = (await stored()).n;
      await field("n").click();
      await field("n").fill("17");
      await count();
      await awayAndBack();
      assert.equal((await stored()).n, before, "parameteren ble sendt inn av vindusbyttet");
      assert.equal(await field("n").inputValue(), "17");
      assert.equal(await changes(), 0);
      await field("n").press("Enter");
      await t.until(async () => (await stored()).n === "17", "Enter sender inn");
      assert.equal(await changes(), 1);
    });

    it("sender inn én gang når fokus flytter seg i appen etterpå", async () => {
      await open();
      await field("n").click();
      await field("n").fill("18");
      await count();
      await awayAndBack();
      await panel().locator(".probability-hode h2").click();
      await t.until(async () => (await stored()).n === "18", "klikk i appen sender inn");
      assert.equal(await changes(), 1);
    });

    it("med mer tekst etter returen sendes hele verdien én gang", async () => {
      await open();
      await field("n").click();
      await field("n").fill("1");
      await count();
      await awayAndBack();
      await t.page.keyboard.type("9");
      await field("n").press("Enter");
      await t.until(async () => (await stored()).n === "19", "hele verdien");
      assert.equal(await changes(), 1);
    });

    it("vanlig innsending og blur uten vindusbytte virker som før", async () => {
      await open();
      await field("n").click();
      await field("n").fill("21");
      await count();
      await field("n").press("Enter");
      await t.until(async () => (await stored()).n === "21", "Enter");
      assert.equal(await changes(), 1);
      await field("n").fill("22");
      await panel().locator(".probability-hode h2").click();
      await t.until(async () => (await stored()).n === "22", "blur i appen");
    });
  });
});
