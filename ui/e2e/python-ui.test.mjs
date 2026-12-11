// Grensesnittet: tilstander, kjørestripe, skjermleserkanal, tastatur, feilkort og navneforslag.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { start } from "./python-harness.mjs";

let app;
before(async () => (app = await start()));
after(() => app?.stop());

const panel = () => app.page.locator(".python-panel");
const runButton = () => app.page.getByRole("button", { name: /^Kjør main\.py$/ });
const stopButton = () => app.page.getByRole("button", { name: "Stopp", exact: true });
const phase = () => panel().getAttribute("data-phase");

async function runCode(code) {
  await app.setCode(code);
  await app.run();
  await app.finished();
}

/** Skriv i editoren som en elev, tegn for tegn. */
async function type(text) {
  await app.page.keyboard.type(text, { delay: 20 });
}

test("Kjør blir til Stopp mens programmet går; Tøm er aria-disabled uten utskrift", async () => {
  assert.equal(await phase(), "ready");
  assert.equal(await runButton().getAttribute("aria-disabled"), "false");
  assert.equal(await stopButton().count(), 0);
  assert.equal(
    await app.page.getByRole("button", { name: "Tøm", exact: true }).getAttribute("aria-disabled"),
    "true",
  );
  await app.setCode('print("start")\nwhile True:\n    pass');
  await app.run();
  await app.output().getByText("start").waitFor();
  assert.equal(await phase(), "running");
  assert.equal(await runButton().count(), 0);
  assert.equal(await stopButton().getAttribute("aria-disabled"), "false");
  await stopButton().click();
  await app.finished();
  assert.equal(await phase(), "stopped");
  assert.equal(await stopButton().count(), 0);
  assert.equal(await app.page.locator(".python-phase-text").innerText(), "Stoppet på linje 3");
});

test("sluttlinjen sier hvor lang tid kjøringen tok", async () => {
  await runCode('print("hei")');
  assert.equal(await phase(), "done");
  assert.match(await app.output().innerText(), /Ferdig på [\d,]+ s/);
});

test("resultatfeltet er ikke en live region; skjermleseren får en dosert kanal", async () => {
  assert.equal(await app.output().getAttribute("aria-live"), null);
  assert.equal(await app.output().getAttribute("role"), "region");
  await runCode('print("en")\nprint("to")');
  await app
    .spoken()
    .filter({ hasText: /Ferdig\. 2 linjer\./ })
    .waitFor();
});

test("mye utskrift oppsummeres for skjermleseren", async () => {
  await app.setCode('for i in range(50):\n    print("linje", i)\nimport time\ntime.sleep(1)');
  await app.run();
  await app
    .spoken()
    .filter({ hasText: /50 nye linjer\. Siste: linje 49/ })
    .waitFor();
  await app.finished();
});

test("feil leses som varsel, og Gå til linje flytter markøren dit", async () => {
  await runCode("radius = 2\nprint(3.14 * raduis**2)");
  assert.equal(await phase(), "error");
  await app
    .alerted()
    .filter({ hasText: /Feil på linje 2\. Python kjenner ikke navnet «raduis»/ })
    .waitFor();
  const text = await app.output().innerText();
  assert.match(text, /Mente du radius\?/);
  await app.page.getByRole("button", { name: "Gå til linje 2" }).click();
  assert.equal(await app.page.locator(".cm-activeLine").innerText(), "print(3.14 * raduis**2)");
  assert.ok(await app.page.locator(".cm-content").evaluate((el) => el === document.activeElement));
});

test("vanlige feil får norsk forklaring; ukjente bare Pythons melding", async () => {
  await runCode(
    'alder = input("Alder? ") if False else "15"\nprint("Om ett år: " + int(alder) + 1)',
  );
  assert.match(await app.output().innerText(), /Tekst og tall kan ikke legges sammen/);
  await runCode("print(1/0)");
  assert.match(await app.output().innerText(), /Deling med null/);
  await runCode("liste = [1, 2]\nprint(liste[2])");
  assert.match(await app.output().innerText(), /Plassen finnes ikke i listen/);
  await runCode('raise LookupError("noe rart")');
  const text = await app.output().innerText();
  assert.match(text, /Feil på linje 1/);
  await app.page.getByText("Vis feilmeldingen fra Python").click();
  assert.match(await app.output().innerText(), /LookupError: noe rart/);
});

test("arket merkes når koden endres etter en kjøring", async () => {
  await runCode('print("a")');
  assert.equal(await app.page.locator(".python-stale").count(), 0);
  await app.page.locator(".cm-content").click();
  await app.page.keyboard.press("End");
  await type(" ");
  await app.page.locator(".python-stale").waitFor();
});

test("tastatur: Ctrl/⌘+Enter kjører, Ctrl/⌘+. stopper", async () => {
  await app.setCode('print("start")\nwhile True:\n    pass');
  const runs = Number(await panel().getAttribute("data-runs"));
  await app.page.keyboard.press("ControlOrMeta+Enter");
  await app.output().getByText("start").waitFor();
  await app.page.keyboard.press("ControlOrMeta+Period");
  await panel()
    .and(app.page.locator(`[data-runs="${runs + 1}"]`))
    .waitFor();
  assert.equal(await phase(), "stopped");
});

test("tastatur: F6 går mellom editor, kjørestripe og resultat; Alt+F8 til feillinjen", async () => {
  await runCode("x = 1\ny = x +\nprint(y)");
  await app.page.locator(".cm-content").click();
  await app.page.keyboard.press("F6");
  assert.equal(
    await app.page.evaluate(() => document.activeElement?.classList.contains("python-run")),
    true,
  );
  await app.page.keyboard.press("F6");
  assert.equal(
    await app.page.evaluate(() => document.activeElement?.classList.contains("python-console")),
    true,
  );
  await app.page.keyboard.press("F6");
  assert.ok(await app.page.locator(".cm-content").evaluate((el) => el === document.activeElement));
  await app.page.keyboard.press("Shift+F6");
  assert.equal(
    await app.page.evaluate(() => document.activeElement?.classList.contains("python-console")),
    true,
  );
  await app.page.keyboard.press("Alt+F8");
  assert.equal(await app.page.locator(".cm-activeLine").innerText(), "y = x +");
});

test("Escape og deretter Tab flytter fokus ut av editoren; ellers gir Tab innrykk", async () => {
  await app.setCode("if True:\nprint(1)");
  await app.page.locator(".cm-line").nth(1).click();
  await app.page.keyboard.press("Home");
  await app.page.keyboard.press("Tab");
  assert.equal(await app.page.locator(".cm-line").nth(1).innerText(), "    print(1)");
  await app.page.keyboard.press("Escape");
  await app.page.keyboard.press("Tab");
  assert.equal(
    await app.page.locator(".cm-content").evaluate((el) => el === document.activeElement),
    false,
  );
});

test("navneforslag kommer etter en pause; Enter gir ny linje, Tab velger", async () => {
  await app.setCode("");
  await app.page.locator(".cm-content").click();
  await type("pri");
  const list = app.page.locator(".cm-tooltip-autocomplete");
  await list.waitFor();
  assert.match(await list.innerText(), /print/);
  await app.page.keyboard.press("Enter");
  const lines = (await app.page.locator(".cm-line").allInnerTexts()).map((l) => l.trim());
  assert.deepEqual(lines, ["pri", ""]);
  // Enter lukker lista; vent på det, så ventingen under ikke treffer den gamle lista.
  await list.waitFor({ state: "detached" });
  await type("pri");
  await list.getByText("print").first().waitFor();
  // CodeMirror godtar ikke et forslag de første 75 ms etter at lista åpnes (interactionDelay).
  await app.page.waitForTimeout(150);
  await app.page.keyboard.press("Tab");
  assert.equal(await app.page.locator(".cm-line").nth(1).innerText(), "print");
});

test("navneforslag: elevens egne navn, Escape lukker til neste ord", async () => {
  await app.setCode("");
  await app.page.locator(".cm-content").click();
  await type("hastighet = 3\nhas");
  const list = app.page.locator(".cm-tooltip-autocomplete");
  await list.waitFor();
  assert.match(await list.innerText(), /hastighet/);
  await app.page.keyboard.press("Escape");
  await type("t");
  await app.page.waitForTimeout(500);
  assert.equal(await list.count(), 0);
});

test("navneforslag foreslår aldri kodemaler", async () => {
  await app.setCode("");
  await app.page.locator(".cm-content").click();
  await type("fo");
  const list = app.page.locator(".cm-tooltip-autocomplete");
  await list.waitFor();
  const options = await list.locator("li").allInnerTexts();
  assert.ok(
    options.every((o) => !o.includes("in ") && !o.includes(":")),
    options.join(" | "),
  );
});

test("skriftstørrelsen i kode og resultat følger den globale tekststørrelsen", async () => {
  const size = (sel) =>
    app.page
      .locator(sel)
      .first()
      .evaluate((el) => getComputedStyle(el).fontSize);
  assert.equal(
    await panel().evaluate((el) => getComputedStyle(el).getPropertyValue("--code-size").trim()),
    "17px",
  );
  assert.equal(await size(".cm-content"), "17px");
  assert.equal(await size(".python-console"), "17px");
});

test("ingen feil i konsollen", () => {
  assert.deepEqual(app.errors, []);
});
