// F1 i Python-editoren (bare Python-kategorien, kodeblokk, «Sett inn» i editoren) og innlimingssperren
// i eksamensmodus for CodeMirror-editoren.
import assert from "node:assert/strict";
import { after, before, describe, test } from "node:test";
import { start } from "./python-harness.mjs";
import { EXAM_SKIP } from "./exam-off.mjs";

describe("F1 i Python-editoren", () => {
  let app;
  before(async () => (app = await start()));
  after(() => app?.stop());

  const dialog = () => app.page.getByRole("dialog", { name: "Kommandohjelp" });
  const code = () => app.page.locator(".cm-content").innerText();

  test("åpner hjelpen med bare Python, og ordet ved markøren som søk", async () => {
    await app.setCode("x = 4\ny = sqrt(x)\n");
    // Markøren på «sqrt» i linje 2.
    await app.page.locator(".cm-content").click();
    await app.page.keyboard.press("ControlOrMeta+Home");
    await app.page.keyboard.press("ArrowDown");
    for (let i = 0; i < 6; i++) await app.page.keyboard.press("ArrowRight");
    await app.page.keyboard.press("F1");
    await dialog().waitFor();
    assert.equal(await dialog().getByRole("searchbox").inputValue(), "sqrt");
    // Ingen kategorivelger: bare Python gjelder.
    assert.equal(await dialog().getByRole("combobox").count(), 0);
    // Lista fylles når søket er besvart.
    await dialog().getByRole("button", { name: "math.sqrt" }).waitFor();
    const names = await dialog().locator(".help-list button").allInnerTexts();
    assert.ok(names.includes("math.sqrt") && names.includes("np.sqrt"), names.join());
    // Ingen CAS-treff som «Kvadratrot».
    assert.ok(
      names.every((n) => /sqrt/.test(n)),
      names.join(),
    );
    await dialog().getByRole("button", { name: "math.sqrt" }).click();
    await dialog().locator("pre.help-code").first().waitFor();
    const block = await dialog().locator("pre.help-code").first().innerText();
    assert.match(block, /\n/);
    assert.match(block, /math\.sqrt/);
    const whitespace = await dialog()
      .locator("pre.help-code")
      .first()
      .evaluate((e) => getComputedStyle(e).whiteSpace);
    assert.equal(whitespace, "pre");
  });

  test("«Sett inn» legger eksempelet i editoren, ikke i inntastingsfeltet", async () => {
    await dialog()
      .getByRole("button", { name: /^Sett inn/ })
      .first()
      .click();
    await dialog().waitFor({ state: "detached" });
    await app.page.waitForFunction(() =>
      document.querySelector(".cm-content").innerText.includes("import math"),
    );
    const text = await code();
    assert.match(text, /x = 4/);
    assert.match(text, /import math/);
    assert.equal(
      (await app.page.locator(".cm-content:focus, .cm-content :focus").count()) > 0,
      true,
    );
    assert.equal(await app.page.getByRole("combobox", { name: "Inntasting" }).count(), 0);
  });

  test("F1 uten ord åpner hele Python-listen; Python vises ikke i vanlig hjelp", async () => {
    await app.setCode("");
    await app.page.locator(".cm-content").click();
    await app.page.keyboard.press("F1");
    await dialog().waitFor();
    assert.equal(await dialog().getByRole("searchbox").inputValue(), "");
    await dialog().locator(".help-list button").nth(39).waitFor();
    await dialog().getByRole("button", { name: "Lukk", exact: true }).click();
    await dialog().waitFor({ state: "detached" });
    // Hjelpen fra overskriften er den vanlige: ingen Python-kategori.
    await app.menu("Hjelp og hurtigtaster …");
    await dialog().waitFor();
    const options = await dialog().getByRole("combobox").locator("option").allInnerTexts();
    assert.ok(!options.includes("Python"), options.join());
    const names = await dialog().locator(".help-list button").allInnerTexts();
    assert.ok(!names.includes("math.sqrt"));
    await dialog().getByRole("button", { name: "Lukk", exact: true }).click();
  });
});

describe("eksamen: innlimingssperre i Python-editoren", { skip: EXAM_SKIP }, () => {
  let app;
  before(async () => {
    app = await start();
    await app.rpc("exam_start", { blockPaste: true, utcOffsetMinutes: 0 });
    await app.page.reload();
    await app.idle();
    await app.app("Python");
    await app.page.locator(".cm-content").waitFor();
  });
  after(async () => {
    await app?.rpc("exam_end").catch(() => {});
    await app?.stop();
  });

  const paste = (text) =>
    app.page.locator(".cm-content").evaluate((field, text) => {
      const data = new DataTransfer();
      data.setData("text/plain", text);
      const event = new ClipboardEvent("paste", {
        clipboardData: data,
        bubbles: true,
        cancelable: true,
      });
      field.dispatchEvent(event);
      return event.defaultPrevented;
    }, text);
  const code = () => app.page.locator(".cm-content").innerText();
  const blocked = async () => (await app.rpc("exam_status")).pasteBlocked;

  test("tekst utenfra stoppes, tekst kopiert i appen kan limes inn", async () => {
    await app.page.locator(".cm-content").click();
    await paste("print('utenfra')");
    assert.doesNotMatch(await code(), /utenfra/);
    assert.equal(await blocked(), 1);

    await app.page.keyboard.type("a = 5");
    await app.page.keyboard.press("Shift+Home");
    // Kopiering inne i editoren (CodeMirror fyller utklippstavlen selv).
    await app.page.locator(".cm-content").evaluate((field) => {
      field.dispatchEvent(
        new ClipboardEvent("copy", {
          clipboardData: new DataTransfer(),
          bubbles: true,
          cancelable: true,
        }),
      );
    });
    await app.page.keyboard.press("End");
    await paste("a = 5");
    assert.match(await code(), /a = 5a = 5\s*$/);
    assert.equal(await blocked(), 1);
  });

  test("dra og slipp utenfra stoppes", async () => {
    const before = await code();
    const stopped = await app.page.locator(".cm-content").evaluate((field) => {
      const data = new DataTransfer();
      data.setData("text/plain", "import os");
      const event = new DragEvent("drop", { dataTransfer: data, bubbles: true, cancelable: true });
      field.dispatchEvent(event);
      return event.defaultPrevented;
    });
    assert.equal(stopped, true);
    assert.equal(await code(), before);
    assert.equal(await blocked(), 2);
  });
});
