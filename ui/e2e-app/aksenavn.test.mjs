// Aksenavnene i grafikken i den ekte appen (WKWebView): boksene x og y, redigering med pekeren og
// tastaturet, og skjermbilder i `skjermbilder/aksenavn-<steg>.png`. Hver test har sin egen app.
// Vi venter på tilstand (DOM), aldri på tid.
import assert from "node:assert/strict";
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { afterEach, beforeEach, describe, it } from "node:test";
import { startApp, SHOTS } from "./app.mjs";
import { cropToPng, decodePng } from "./png.mjs";

let app;
let b;

const until = (what, check, timeout = 30_000) =>
  b.waitUntil(check, { timeout, timeoutMsg: `ventet på: ${what}`, interval: 100 });
const xBox = () => b.$('.axis-name[data-axis="x"] button');
const yBox = () => b.$('.axis-name[data-axis="y"] button');
const xField = () => b.$('.axis-name[data-axis="x"] input');

/** Grafikkflaten til `skjermbilder/<name>.png`; gir stien. Klippes fra vindusbildet. */
async function shotOfGraphics(name) {
  mkdirSync(SHOTS, { recursive: true });
  const file = path.join(SHOTS, `${name}.png`);
  const rect = await b.execute(() => {
    const r = document.querySelector(".graphics-surface").getBoundingClientRect();
    return { x: r.x, y: r.y, w: r.width, h: r.height, wide: innerWidth };
  });
  const png = decodePng(Buffer.from(await b.takeScreenshot(), "base64"));
  const scale = png.width / rect.wide;
  const box = {
    x: Math.round(rect.x * scale),
    y: Math.round(rect.y * scale),
    w: Math.round(rect.w * scale),
    h: Math.round(rect.h * scale),
  };
  writeFileSync(file, cropToPng(png, box));
  console.log(`skjermbilde: ${file}`);
  return file;
}

const focused = () =>
  b.execute(() => {
    const el = document.activeElement;
    return el ? `${el.tagName}:${el.getAttribute("aria-label") ?? ""}` : "";
  });

describe("aksenavn i grafikken i den ekte appen (WKWebView)", () => {
  beforeEach(
    async () => {
      app = await startApp();
      b = app.browser;
      await (await xBox()).waitForDisplayed();
    },
    { timeout: 120_000 },
  );
  afterEach(() => app?.stop());

  it("viser boksene x og y, og et klikk på en boks lar eleven skrive et nytt navn", async () => {
    assert.equal(await (await xBox()).getText(), "x");
    assert.equal(await (await yBox()).getText(), "y");
    // Boksene har tilgjengelig navn og er minst 24 × 24 piksler.
    assert.equal(
      await (await xBox()).getAttribute("aria-label"),
      "Navn på x-aksen: x. Trykk Enter for å endre",
    );
    const size = await b.execute(() => {
      const r = document.querySelector('.axis-name[data-axis="y"] button').getBoundingClientRect();
      return [r.width, r.height];
    });
    assert.ok(size[0] >= 24 && size[1] >= 24, `${size}`);
    await shotOfGraphics("aksenavn-1-bokser");

    await (await xBox()).click();
    const field = await xField();
    await field.waitForDisplayed();
    assert.equal(await focused(), "INPUT:Navn på x-aksen", "fokus står i feltet");
    await b.keys(["Backspace", ..."tid (s)".split("")]);
    await shotOfGraphics("aksenavn-2-redigerer");

    await b.keys("Enter");
    await until("navnet står i boksen", async () => (await (await xBox()).getText()) === "tid (s)");
    assert.equal(
      await focused(),
      "BUTTON:Navn på x-aksen: tid (s). Trykk Enter for å endre",
      "fokus tilbake på boksen",
    );
    await shotOfGraphics("aksenavn-3-lagret");
  });

  it("Tab og Enter redigerer, og Escape avbryter", async () => {
    // Boksen nås med Tab fra lerretet.
    await b.execute(() => document.querySelector(".graphics canvas").focus());
    await b.keys("Tab");
    assert.equal(await focused(), "BUTTON:Navn på x-aksen: x. Trykk Enter for å endre");
    await b.keys("Enter");
    await (await xField()).waitForDisplayed();
    await b.keys("z");
    await b.keys("Escape");
    await until(
      "redigeringen er avbrutt",
      async () => (await b.$$(".axis-name input")).length === 0,
    );
    assert.equal(await (await xBox()).getText(), "x");
  });
});
