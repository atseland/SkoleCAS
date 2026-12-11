// Vindusbytte midt i inntastingen i den ekte appen (WKWebView). Testen kjører i bakgrunnen og kan ikke
// ta fokus fra skrivebordet, så selve bytte-hendelsene sendes av testen i den rekkefølgen som er målt
// én gang med et ekte bytte (appen i forgrunnen, Finder aktivert):
//   change (på feltet) → blur (på feltet, som fortsatt er aktivt element) → blur (på window),
//   og ved retur: focus (window) → focus (feltet). Ingen focusout, ingen visibilitychange.
// Det testen faktisk prøver mot WKWebView, er at et vanlig fokusbytte i appen (Tab) har `body` som
// aktivt element ved `blur`, og at feltene oppfører seg riktig i begge tilfellene.
import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { MOD, startApp } from "./app.mjs";

let app;
let b;

const until = (what, check, timeout = 30_000) =>
  b.waitUntil(check, { timeout, timeoutMsg: `ventet på: ${what}`, interval: 100 });
const tab = (name) => b.$(`//*[@role="tab"][normalize-space()="${name}"]`);
const output = () =>
  b.execute(() =>
    (document.querySelector(".probability-value output")?.textContent ?? "").replace(/\s/g, ""),
  );

describe("vindusbytte i den ekte appen (WKWebView)", () => {
  before(
    async () => {
      app = await startApp();
      b = app.browser;
    },
    { timeout: 120_000 },
  );
  after(() => app?.stop());

  // Først, mens grafikken er framme.
  it("aksenavnet blir stående i boksen ved vindusbytte og lagres med Enter", async () => {
    const box = await b.$('.axis-name[data-axis="x"] button');
    await box.waitForDisplayed();
    await box.click();
    const field = await b.$('.axis-name[data-axis="x"] input');
    await field.waitForDisplayed();
    await b.keys("tid");
    await b.execute(() => {
      const field = document.activeElement;
      field.dispatchEvent(new FocusEvent("blur"));
      window.dispatchEvent(new FocusEvent("blur"));
      window.dispatchEvent(new FocusEvent("focus"));
      field.dispatchEvent(new FocusEvent("focus"));
    });
    assert.equal(await (await b.$('.axis-name[data-axis="x"] input')).getValue(), "tid");
    await b.keys("Enter");
    await until(
      "navnet lagres",
      async () => (await (await b.$('.axis-name[data-axis="x"] button')).getText()) === "tid",
    );
  });

  it("sannsynlighetsfeltet beholder teksten ved vindusbytte og sender inn med Enter", async () => {
    await (await tab("Sannsynlighet")).click();
    const field = await b.$("#probability-n");
    await field.waitForDisplayed();
    await until("svaret vises", async () => (await output()) !== "");
    const before = await output();
    await field.click();
    // WebDriver sin `clear`/`setValue` blurrer feltet; tastene gir en vanlig redigering.
    await b.keys([MOD, "a"]);
    await b.keys("17");
    await b.execute(() => {
      const field = document.getElementById("probability-n");
      window.__changes = 0;
      field.addEventListener("change", () => window.__changes++);
    });

    // Vindusbytte, i målt rekkefølge, og retur.
    await b.execute(() => {
      const field = document.getElementById("probability-n");
      field.dispatchEvent(new Event("change", { bubbles: true }));
      field.dispatchEvent(new FocusEvent("blur"));
      window.dispatchEvent(new FocusEvent("blur"));
      window.dispatchEvent(new FocusEvent("focus"));
      field.dispatchEvent(new FocusEvent("focus"));
    });
    assert.equal(await output(), before, "vindusbyttet sendte inn parameteren");
    assert.equal(await field.getValue(), "17");
    assert.equal(await b.execute(() => window.__changes), 0);

    await b.keys("Enter");
    await until("Enter sender inn", async () => (await output()) !== before);
    assert.ok((await b.execute(() => window.__changes)) >= 1);
  });

  it("Tab i appen flytter fokus med body som aktivt element ved blur, og sender inn", async () => {
    const field = await b.$("#probability-n");
    await field.click();
    await b.keys([MOD, "a"]);
    await b.keys("18");
    const before = await output();
    await b.execute(() => {
      window.__blurs = [];
      document.addEventListener(
        "blur",
        (e) => window.__blurs.push(e.target === document.activeElement ? "vindu" : "app"),
        true,
      );
    });
    await b.keys("Tab");
    await until("Tab sender inn", async () => (await output()) !== before);
    const blurs = await b.execute(() => window.__blurs);
    assert.deepEqual(blurs, ["app"], "Tab ble regnet som vindusbytte");
  });

  it("en regnearkcelle beholder halvferdig tekst ved vindusbytte", async () => {
    await (await tab("Regneark")).click();
    const cell = await b.$('[data-cell="A1"]');
    await cell.waitForDisplayed();
    await cell.click();
    await b.keys("=12+");
    await b.execute(() => {
      const field = document.activeElement;
      field.dispatchEvent(new Event("change", { bubbles: true }));
      field.dispatchEvent(new FocusEvent("blur"));
      window.dispatchEvent(new FocusEvent("blur"));
      window.dispatchEvent(new FocusEvent("focus"));
      field.dispatchEvent(new FocusEvent("focus"));
    });
    assert.equal(await b.execute(() => document.activeElement.value), "=12+");
    await b.keys("3");
    await b.keys("Enter");
    await until("cellen viser 15", async () => (await cell.getText()) === "15");
  });
});
