// Figurer (alt-tekst, Kopier, Lagre), Kopier som bilde, Visning, Storskjerm, skillelinjen,
// sanntidssjekken med Ruff og knappen som viser at programmet venter på svar.
import assert from "node:assert/strict";
import { after, before, beforeEach, test } from "node:test";
import { start } from "./python-harness.mjs";

const chromium = process.env.BROWSER !== "webkit";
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
const viewButton = () => app.page.getByRole("button", { name: "Visning" });
const codeSize = () => panel().evaluate((el) => getComputedStyle(el).getPropertyValue("--code-size").trim());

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
    const [item] = await navigator.clipboard.read();
    if (!item?.types.includes("image/png")) return null;
    const bitmap = await createImageBitmap(await item.getType("image/png"));
    return { width: bitmap.width, height: bitmap.height };
  });
}

beforeEach(async () => {
  // Hver test begynner med standardvalgene og tomt dokument.
  await app.page.evaluate(() => {
    for (const key of Object.keys(localStorage)) if (key.startsWith("skolecas.python.")) localStorage.removeItem(key);
  });
  await app.fresh();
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
  const alts = await app.page.locator(".python-figure img").evaluateAll((imgs) => imgs.map((i) => i.alt));
  assert.equal(alts.length, 2);
  assert.match(alts[0], /^Figur 1: «To funksjoner»\. Diagram med 2 kurver\. Forklaring: «f» og «g»\./);
  assert.match(alts[0], /x-aksen \(«x»\) går fra −2 til 2, y-aksen fra/);
  assert.match(alts[1], /^Figur 2: Diagram med 3 søyler\./);
});

test("figurer kan kopieres og lagres", async () => {
  await runCode("import matplotlib.pyplot as plt\nplt.plot([1, 2, 3], [1, 4, 9])\nplt.show()");
  const download = app.page.waitForEvent("download");
  await button("Lagre Figur 1").click();
  assert.equal((await download).suggestedFilename(), "program-figur-1.png");
  await button("Kopier Figur 1").click();
  const caption = app.page.locator(".python-figure figcaption");
  await caption.getByText(/Kopiert ✓|Kunne ikke kopiere/).waitFor();
  if (chromium) {
    assert.match(await caption.innerText(), /Kopiert ✓/);
    const image = await clipboardImage();
    assert.ok(image && image.width > 600, JSON.stringify(image));
  }
});

test("Kopier som bilde; Kjør og kopier når koden er endret", async () => {
  const copy = () => app.page.locator(".python-copy");
  assert.equal(await copy().getAttribute("aria-disabled"), "true");
  await runCode('print("første")\nimport matplotlib.pyplot as plt\nplt.plot([1, 2], [2, 1])\nplt.show()');
  assert.equal(await copy().innerText(), "Kopier som bilde");
  const runs = Number(await panel().getAttribute("data-runs"));
  const downloads = [];
  app.page.on("download", (d) => downloads.push(d.suggestedFilename()));
  await copy().click();
  await copy().getByText(/Kopiert ✓|Lagret som fil/).waitFor();
  if (chromium) {
    const image = await clipboardImage();
    assert.ok(image && image.width === 1520 && image.height > 400, JSON.stringify(image));
  } else if ((await copy().innerText()) === "Lagret som fil") {
    // Uten utklippstavle lagres bildet som fil i stedet.
    await app.page.waitForTimeout(500);
    assert.deepEqual(downloads, ["program-resultat.png"]);
  }
  assert.equal(Number(await panel().getAttribute("data-runs")), runs, "kopiering kjører ikke koden på nytt");

  await app.page.locator(".cm-content").click();
  await app.page.keyboard.press("ControlOrMeta+End");
  await app.page.keyboard.type("\nprint('andre')");
  await button("Kjør og kopier").waitFor();
  await button("Kjør og kopier").click();
  await panel().and(app.page.locator(`[data-runs="${runs + 1}"]`)).waitFor();
  await app.output().getByText("andre").waitFor();
  await copy().getByText(/Kopiert ✓|Lagret som fil/).waitFor();
});

test("Visning: Storskjerm har egen skriftstørrelse, tykk markør og linjebryting", async () => {
  assert.equal(await codeSize(), "15px");
  await choose("Storskjerm");
  assert.equal(await codeSize(), "24px");
  assert.equal(await panel().getAttribute("data-large"), "");
  assert.equal(await app.page.locator(".cm-editor .cm-lineWrapping").count(), 1);
  await button("Større skrift").click();
  assert.equal(await codeSize(), "28px");
  await choose("Storskjerm");
  assert.equal(await codeSize(), "15px", "vanlig størrelse er uendret");
  assert.equal(await app.page.locator(".cm-editor .cm-lineWrapping").count(), 0);
  await choose("Storskjerm");
  assert.equal(await codeSize(), "28px", "Storskjerm husker sin egen størrelse");
});

test("Visning lukkes med Escape, og fokus går tilbake til knappen", async () => {
  await viewButton().click();
  assert.equal(await viewButton().getAttribute("aria-expanded"), "true");
  assert.ok(await app.page.getByLabel("Storskjerm").evaluate((el) => el === document.activeElement));
  await app.page.keyboard.press("Escape");
  assert.equal(await viewButton().getAttribute("aria-expanded"), "false");
  assert.ok(await viewButton().evaluate((el) => el === document.activeElement));
});

test("Visning: over hverandre, uten skillelinje", async () => {
  await choose("Over hverandre");
  await app.page.keyboard.press("Escape");
  assert.equal(await app.page.getByRole("separator").count(), 0);
  const [code, output] = await app.page
    .locator(".python-side")
    .evaluateAll((sides) => sides.map((s) => s.getBoundingClientRect().toJSON()));
  assert.ok(output.top >= code.bottom, `${output.top} >= ${code.bottom}`);
});

test("skillelinjen flyttes med piltaster, Home/End og Enter", async () => {
  const separator = app.page.getByRole("separator", { name: "Skillelinje mellom kode og resultat" });
  const codeWidth = () => app.page.locator(".python-side").first().evaluate((el) => el.getBoundingClientRect().width);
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
  await app.page.keyboard.press("Enter");
  assert.equal(await separator.getAttribute("aria-valuenow"), "50");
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
  await app.spoken().filter({ hasText: /Linje 2: Python kjenner ikke navnet «raduis»/ }).waitFor();
  // Nå står markøren på linje 2: merknaden der skjules, og linjen eleven forlot, får sin.
  await mark.filter({ hasText: "hoyde" }).waitFor();
  assert.equal(await mark.count(), 1);
  await choose("Sjekk koden mens jeg skriver");
  await app.page.keyboard.press("Escape");
  assert.equal(await mark.count(), 0);
});

test("ved input() viser en knapp at programmet venter, også når eleven har rullet opp", async () => {
  await app.setCode('for i in range(80):\n    print("linje", i)\nsvar = input("Hva nå? ")\nprint("Du svarte", svar)');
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
