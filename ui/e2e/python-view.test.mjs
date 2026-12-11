// Figurer (alt-tekst, Kopier, Lagre), Kopier som bilde, Visning, Storskjerm, skillelinjen,
// sanntidssjekken med Ruff og knappen som viser at programmet venter på svar.
import assert from "node:assert/strict";
import { after, before, beforeEach, test } from "node:test";
import { BROWSER } from "./harness.mjs";
import { start } from "./python-harness.mjs";

const chromium = BROWSER !== "webkit";
let app;
before(async () => {
  app = await start();
  // Utklippstavla i hodeløs Chromium krever tillatelse. WebKit har ikke disse tillatelsene; der
  // godtar testene at bildet lagres som fil i stedet.
  if (chromium) await app.page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
});
after(() => app?.stop());

const panel = () => app.page.locator(".python-panel");
const button = (name) => app.page.getByRole("button", { name, exact: true });
const viewButton = () =>
  app.page.locator(".workspace").getByRole("button", { name: "Valg for Python" });
const codeSize = () =>
  panel().evaluate((el) => getComputedStyle(el).getPropertyValue("--code-size").trim());

async function runCode(code) {
  await app.setCode(code);
  await app.run();
  await app.finished();
}

/** Åpne Visning og kryss av eller velg `label`. */
async function choose(label) {
  if ((await viewButton().getAttribute("aria-expanded")) !== "true") await viewButton().click();
  await app.page.getByLabel(label, { exact: true }).click();
}

/** Bildet på utklippstavla, som { width, height }, eller null. */
async function clipboardImage() {
  return app.page.evaluate(async () => {
    const item = (await navigator.clipboard.read()).at(0);
    if (!item?.types.includes("image/png")) return null;
    const bitmap = await createImageBitmap(await item.getType("image/png"));
    return { width: bitmap.width, height: bitmap.height };
  });
}

beforeEach(async () => {
  // Hver test begynner med standardvalgene og tomt dokument.
  await app.fresh();
  if (chromium) await app.page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
});

test("plott får alt-tekst fra backenden: type, tittel, forklaring og akser", async () => {
  await runCode(
    [
      "import numpy as np",
      "import matplotlib.pyplot as plt",
      "x = np.linspace(-2, 2, 50)",
      'plt.plot(x, x**2, label="f")',
      'plt.plot(x, x**3, label="g")',
      'plt.title("To funksjoner")',
      'plt.xlabel("x")',
      "plt.xlim(-2, 2)",
      "plt.legend()",
      "plt.show()",
      'plt.bar(["a", "b", "c"], [3, 1, 2])',
      "plt.show()",
    ].join("\n"),
  );
  const alts = await app.page
    .locator(".python-figure img")
    .evaluateAll((imgs) => imgs.map((i) => i.alt));
  assert.equal(alts.length, 2);
  assert.match(
    alts[0],
    /^Figur 1: «To funksjoner»\. Diagram med 2 kurver\. Forklaring: «f» og «g»\./,
  );
  assert.match(alts[0], /x-aksen \(«x»\) går fra −2 til 2, y-aksen fra/);
  assert.match(alts[1], /^Figur 2: Diagram med 3 søyler\./);
});

test("figurer kan kopieres og lagres", async () => {
  await runCode("import matplotlib.pyplot as plt\nplt.plot([1, 2, 3], [1, 4, 9])\nplt.show()");
  const png = await app.written("main-figur-1.png", () => button("Lagre … Figur 1").click());
  assert.equal(png.subarray(1, 4).toString(), "PNG");
  await button("Kopier Figur 1").click();
  const actions = app.page.locator(".python-figure .python-figure-actions");
  await actions.getByText(/Kopiert ✓|Kunne ikke kopiere/).waitFor();
  if (chromium) {
    assert.match(await actions.innerText(), /Kopiert ✓/);
    const image = await clipboardImage();
    assert.ok(image && image.width > 600, JSON.stringify(image));
  }
});

test("Kopier som bilde i programmenyen; Kjør og kopier når koden er endret", async () => {
  const menu = () => app.page.getByRole("button", { name: "Program: åpne, eksporter og del" });
  const item = (name) => app.page.getByRole("menuitem", { name });
  await menu().click();
  assert.equal(await item("Kopier som bilde").getAttribute("aria-disabled"), "true");
  await app.page.keyboard.press("Escape");
  await runCode(
    'print("første")\nimport matplotlib.pyplot as plt\nplt.plot([1, 2], [2, 1])\nplt.show()',
  );
  const runs = Number(await panel().getAttribute("data-runs"));
  await menu().click();
  await item("Kopier som bilde").click();
  await app
    .spoken()
    .filter({ hasText: /kopiert som bilde|lagret som fil/ })
    .waitFor();
  if (chromium) {
    const image = await clipboardImage();
    assert.ok(image && image.width === 1520 && image.height > 400, JSON.stringify(image));
  }
  assert.equal(
    Number(await panel().getAttribute("data-runs")),
    runs,
    "kopiering kjører ikke koden på nytt",
  );

  await app.page.locator(".cm-content").click();
  await app.page.keyboard.press("ControlOrMeta+End");
  await app.page.keyboard.type("\nprint('andre')");
  await menu().click();
  await item("Kjør og kopier").click();
  await panel()
    .and(app.page.locator(`[data-runs="${runs + 1}"]`))
    .waitFor();
  await app.output().getByText("andre").waitFor();
  await app
    .spoken()
    .filter({ hasText: /kopiert som bilde|lagret som fil/ })
    .waitFor();
});

test("Storskjerm (global) gir tykk markør og linjebryting, men ingen egen kodestørrelse", async () => {
  assert.equal(await codeSize(), "17px");
  assert.equal(await app.page.locator(".cm-editor .cm-lineWrapping").count(), 0);
  await app.rpc("set_app_settings", {
    settings: { ...(await app.rpc("app_settings")), largeScreen: true },
  });
  await app.page.reload();
  await app.idle();
  await app.app("Python");
  await app.ready();
  assert.equal(
    await codeSize(),
    "17px",
    "forstørringen kommer fra den globale zoomen, ikke fra Python",
  );
  assert.equal(await app.page.locator(".cm-editor .cm-lineWrapping").count(), 1);
});

test("Visning lukkes med Escape, og fokus går tilbake til knappen", async () => {
  await viewButton().click();
  assert.equal(await viewButton().getAttribute("aria-expanded"), "true");
  assert.ok(
    await app.page
      .locator(".python-view-panel input")
      .first()
      .evaluate((el) => el === document.activeElement),
  );
  await app.page.keyboard.press("Escape");
  assert.equal(await viewButton().getAttribute("aria-expanded"), "false");
  assert.ok(await viewButton().evaluate((el) => el === document.activeElement));
});

// Solid 2-grunnlaget S6: fokus flyttes inn i menyen når den åpnes, ikke når den lukkes.
test("Programmenyen gir fokus til første valg når den åpnes, og Escape gir det tilbake", async () => {
  const menu = app.page.getByRole("button", { name: "Program: åpne, eksporter og del" });
  await menu.click();
  assert.equal(await menu.getAttribute("aria-expanded"), "true");
  await app.page.waitForFunction(() => document.activeElement?.closest("[role=menu]") !== null);
  const first = app.page.getByRole("menu").getByRole("menuitem").first();
  assert.ok(await first.evaluate((el) => el === document.activeElement), "første valg har fokus");
  await app.page.keyboard.press("Escape");
  assert.equal(await menu.getAttribute("aria-expanded"), "false");
  assert.ok(await menu.evaluate((el) => el === document.activeElement), "fokus tilbake på knappen");
});

test("Visning: over hverandre, uten skillelinje", async () => {
  await choose("Over hverandre");
  await app.page.keyboard.press("Escape");
  assert.equal(await app.page.getByRole("separator").count(), 0);
  const [code, output] = await app.page
    .locator(".python-code-card, .python-result-card")
    .evaluateAll((sides) => sides.map((s) => s.getBoundingClientRect().toJSON()));
  assert.ok(output.top >= code.bottom, `${output.top} >= ${code.bottom}`);
});

test("skillelinjen flyttes med piltaster, Home/End og Enter", async () => {
  const separator = app.page.getByRole("separator", { name: "Bredden på editoren" });
  const codeWidth = () =>
    app.page.locator(".python-code-card").evaluate((el) => el.getBoundingClientRect().width);
  const before = await codeWidth();
  await separator.focus();
  await app.page.keyboard.press("ArrowRight");
  assert.equal(await separator.getAttribute("aria-valuenow"), "55");
  assert.equal(await separator.getAttribute("aria-valuetext"), "Koden 55 %, resultatet 45 %");
  assert.ok((await codeWidth()) > before);
  await app.page.keyboard.press("Home");
  assert.equal(await separator.getAttribute("aria-valuenow"), "25");
  await app.page.keyboard.press("End");
  assert.equal(await separator.getAttribute("aria-valuenow"), "75");
  // Enter (som dobbeltklikk) gir resultatet hele bredden; en gang til gir tilbake delingen.
  await app.page.keyboard.press("Enter");
  assert.equal(await panel().getAttribute("data-full"), "");
  await app.page.keyboard.press("Enter");
  assert.equal(await panel().getAttribute("data-full"), null);
  assert.equal(await separator.getAttribute("aria-valuenow"), "75");
});

test("sanntidssjekk: bare reelle feil, etter en pause, aldri på linjen markøren står i", async () => {
  await app.setCode("radius = 2\nprint(raduis)\nfor i in range(3):\n    print(i)");
  // Markøren står på siste linje etter innlimingen; feilen på linje 2 vises etter pausen.
  const mark = app.page.locator(".cm-lintRange-error");
  await mark.waitFor();
  assert.equal(await mark.innerText(), "raduis");
  // Ingen merknad på linjen eleven skriver i.
  await app.page.keyboard.press("ControlOrMeta+End");
  await app.page.keyboard.type("\nprint(hoyde)");
  await app.page.waitForTimeout(1500);
  assert.equal(await mark.count(), 1);
  // F8 går til merknaden og leser den opp.
  await app.page.keyboard.press("F8");
  assert.equal(await app.page.locator(".cm-activeLine").innerText(), "print(raduis)");
  await app
    .spoken()
    .filter({ hasText: /Linje 2: Python kjenner ikke navnet «raduis»/ })
    .waitFor();
  // Nå står markøren på linje 2: merknaden der skjules, og linjen eleven forlot, får sin.
  await mark.filter({ hasText: "hoyde" }).waitFor();
  assert.equal(await mark.count(), 1);
  await choose("Sjekk koden mens jeg skriver");
  await app.page.keyboard.press("Escape");
  assert.equal(await mark.count(), 0);
});

test("ved input() viser en knapp at programmet venter, også når eleven har rullet opp", async () => {
  await app.setCode(
    'for i in range(80):\n    print("linje", i)\nsvar = input("Hva nå? ")\nprint("Du svarte", svar)',
  );
  await app.run();
  await app.answerField().waitFor();
  await app.output().evaluate((el) => {
    el.scrollTop = 0;
    el.dispatchEvent(new Event("scroll"));
  });
  const waiting = button("Programmet venter på svar");
  await waiting.waitFor();
  await waiting.click();
  assert.ok(await app.answerField().evaluate((el) => el === document.activeElement));
  await app.answerField().fill("ja");
  await app.answerField().press("Enter");
  await app.finished();
  await app.output().getByText("Du svarte ja").waitFor();
});

test("ingen feil i konsollen", () => {
  assert.deepEqual(app.errors, []);
});
