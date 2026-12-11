// Gjennomgang av fem punkter i den ekte appen (WKWebView), med ett skjermbilde per steg i
// `skjermbilder/<punkt>-<steg>.png`. Hvert punkt er en egen test med en egen app (egen datamappe), så
// en feil i ett punkt ikke skjuler de andre. Påstandene beskriver riktig oppførsel etter
// docs/en-flate.md (Q9, Q10, H1); en test som feiler, er et funn om appen.
// Vi venter på tilstand (DOM), aldri på tid. `__skolecasIdle` finnes bare i nettleseren, ikke i appen.
import assert from "node:assert/strict";
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { afterEach, beforeEach, describe, it } from "node:test";
import { assertWebviewVisible, startApp, SHOTS } from "./app.mjs";
import { contentIn, cropToPng, decodePng } from "./png.mjs";

let app;
let b;

const until = (what, check, timeout = 30_000) =>
  b.waitUntil(check, { timeout, timeoutMsg: `ventet på: ${what}`, interval: 100 });
const fieldSelector = (row) => `[aria-label="CAS-inntasting for rad ${row}"]`;
const field = (row) => b.$(fieldSelector(row));
const tab = (name) => b.$(`//*[@role="tab"][normalize-space()="${name}"]`);
const button = (name) => b.$(`//button[normalize-space()="${name}"]`);

/** Antall lagrede rader: feltene er ett per rad, pluss feltet nederst. */
const savedRows = () =>
  b.execute(() => document.querySelectorAll('[aria-label^="CAS-inntasting for rad "]').length - 1);

/** Teksten i hvert inntastingsfelt (også det nederste), i rekkefølge. */
const inputs = () =>
  b.execute(() =>
    [...document.querySelectorAll('[aria-label^="CAS-inntasting for rad "]')].map((el) => el.value),
  );

/** Skriv en ny rad nederst og vent til den er lagret (eller feilet: da kastes feilen). */
async function type(text) {
  const row = (await savedRows()) + 1;
  const input = await field(row);
  await input.waitForDisplayed();
  await input.setValue(text);
  await b.keys("Enter");
  await until(`rad ${row} «${text}» lagret`, async () => (await savedRows()) >= row);
  return row;
}

/** Radene som vises i grafikken (øyet er trykket), som radnumre. */
const shownRows = () =>
  b.execute(() =>
    [...document.querySelectorAll(".cas-row")]
      .map((row, i) =>
        row.querySelector(".cas-eye")?.getAttribute("aria-pressed") === "true" ? i + 1 : 0,
      )
      .filter(Boolean),
  );

/** Teksten i svaret til rad `n` uten mellomrom. */
const answer = (n) =>
  b.execute(
    (i) =>
      (
        document.querySelectorAll(".cas-row")[i - 1]?.querySelector("output")?.textContent ?? ""
      ).replace(/\s/g, ""),
    n,
  );

/** Hele vinduet til `skjermbilder/<name>.png`; gir stien. */
async function shot(name) {
  mkdirSync(SHOTS, { recursive: true });
  const file = path.join(SHOTS, `${name}.png`);
  writeFileSync(file, Buffer.from(await b.takeScreenshot(), "base64"));
  console.log(`skjermbilde: ${file}`);
  return file;
}

/**
 * Utsnitt av ett element. Element-skjermbildet fra appens WebDriver gir hele vinduet, så utsnittet
 * klippes fra vindusbildet etter getBoundingClientRect.
 */
async function shotOf(selector, name) {
  mkdirSync(SHOTS, { recursive: true });
  const file = path.join(SHOTS, `${name}.png`);
  const rect = await b.execute((s) => {
    const r = document.querySelector(s).getBoundingClientRect();
    return { x: r.x, y: r.y, w: r.width, h: r.height, wide: innerWidth };
  }, selector);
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

/** Andelen av et element som avviker fra bakgrunnen, målt i et skjermbilde av hele vinduet. */
async function contentOf(selector, fullBase64) {
  const rect = await b.execute((s) => {
    const r = document.querySelector(s).getBoundingClientRect();
    return { x: r.x, y: r.y, w: r.width, h: r.height, wide: innerWidth };
  }, selector);
  const png = decodePng(Buffer.from(fullBase64, "base64"));
  const scale = png.width / rect.wide;
  return contentIn(png, {
    x: Math.round(rect.x * scale),
    y: Math.round(rect.y * scale),
    w: Math.round(rect.w * scale),
    h: Math.round(rect.h * scale),
  });
}

describe("gjennomgang i den ekte appen (WKWebView)", () => {
  beforeEach(
    async () => {
      app = await startApp();
      b = app.browser;
      await (await field(1)).waitForDisplayed();
    },
    { timeout: 120_000 },
  );
  afterEach(() => app?.stop());

  it("A1: «Lag glidere» setter gliderradene over raden", async () => {
    await type("f(x) = a x^2 + b");
    const sliders = await b.$(".cas-row .cas-make-sliders button");
    await sliders.waitForDisplayed();
    assert.match(await sliders.getText(), /^Lag glidere a, b$/);
    assert.deepEqual((await inputs()).slice(0, 1), ["f(x) = a x^2 + b"]);
    await shot("A1-for");

    await sliders.click();
    await until("tre lagrede rader (to glidere og f)", async () => (await savedRows()) === 3);
    await until("rad 1 og 2 har glider", () =>
      b.execute(() =>
        [...document.querySelectorAll(".cas-row")]
          .slice(0, 2)
          .every((r) => r.querySelector('input[type="range"]')),
      ),
    );
    await shot("A1-etter");

    const all = await inputs();
    assert.match(all[0], /^a\s*:=/, `rad 1: ${all[0]}`);
    assert.match(all[1], /^b\s*:=/, `rad 2: ${all[1]}`);
    assert.match(all[2], /^f\(x\)\s*=\s*a x\^2 \+ b$/, `rad 3 er f-raden: ${all[2]}`);
    // Gliderne står over f-raden, og f-raden har ikke en egen glider.
    const sliderRows = await b.execute(() =>
      [...document.querySelectorAll(".cas-row")].map(
        (r) => !!r.querySelector('input[type="range"]'),
      ),
    );
    assert.deepEqual(sliderRows.slice(0, 3), [true, true, false]);
    // Raden spør ikke lenger, og f-raden har ikke fått noen feil.
    assert.equal(await (await b.$$(".cas-make-sliders")).length, 0, "knappen står igjen");
    assert.equal((await b.$$("#cas-error-3")).length, 0);
  });

  it("A2: en dobbel definisjon nektes, med «Gå til rad 1» og «Sjekk i stedet om a = 3»", async () => {
    // Q13 (brukerens valg 2026-12-09): `a = 3` etter `a = 5` er ingen påstand. Raden står uten
    // svar, forklarer at et navn bare defineres ett sted, og tilbyr to knapper.
    await type("a = 5");
    await until("a er definert i rad 1", async () => /a=5/.test(await answer(1)));
    await type("a = 3");
    const second = await b.$$(".cas-row");
    const row2 = second[1];
    await until("meldingen «a er definert i rad 1»", async () =>
      /a er definert i rad 1/.test(await row2.getText()),
    );
    assert.match(await row2.getText(), /bare defineres ett sted/, "forklaringen");
    await shot("A2-nektet");
    const goTo = await row2.$(".cas-go-to");
    assert.equal(await goTo.getText(), "Gå til rad 1");
    const check = await row2.$(".cas-check");
    assert.equal(await check.getText(), "Sjekk i stedet om a = 3");
    // Raden gir ikke svar, spør ikke «Mente du», og har ikke lappen «Likning».
    assert.equal((await row2.$$("output")).length, 0, "ingen svar");
    assert.equal((await row2.$$(".cas-ask")).length, 0, "raden spør ikke «Mente du»");
    assert.equal((await row2.$$(".cas-tag")).length, 0, "ingen lapp");
    assert.deepEqual((await inputs()).slice(0, 2), ["a = 5", "a = 3"], "teksten blir stående");

    // Flytt markøren bort fra rad 1, så fokuset kan måles som flyttet.
    await (await field(2)).click();
    await until("rad 2 har fokus", () =>
      b.execute((s) => document.activeElement?.matches(s), fieldSelector(2)),
    );
    await goTo.click();
    await until("rad 1 har fokus", () =>
      b.execute((s) => document.activeElement?.matches(s), fieldSelector(1)),
    );
    const marked = await b.execute(() =>
      [...document.querySelectorAll(".cas-row")].map((r) => r.classList.contains("selected")),
    );
    assert.deepEqual(marked.slice(0, 2), [true, false], "rad 1 er markert som aktiv");
    await shot("A2-gaa-til-rad-1");

    // «Sjekk i stedet om a = 3» gjør raden om til `a == 3`, vist med ≟, og den svarer usann.
    await (await row2.$(".cas-check")).click();
    await until("rad 2 er `a == 3`", async () => (await inputs())[1] === "a == 3");
    await until("svaret usann", async () => /usann/i.test(await answer(2)));
    // Raden tegnes på nytt etter omskrivingen, så den slås opp igjen.
    const inRow2 = (selector) =>
      b.execute(
        (s) => document.querySelectorAll(".cas-row")[1].querySelectorAll(s).length,
        selector,
      );
    assert.equal(await inRow2(".cas-check"), 0, "knappen er borte");
    assert.equal(await inRow2(".cas-go-to"), 0, "ingen lenke til rad 1 for en sjekk");
    assert.equal(await inRow2(".cas-tag"), 0, "en avgjort sjekk har ikke lappen «Likning»");
    assert.equal((await inputs())[0], "a = 5", "rad 1 er uendret");
    // ≟: likhetstegnet har et spørsmålstegn over seg i den formaterte raden.
    // Formelen er MathML (Formula.tsx), og tegnet er ≟ (ett tegn; `\overset{?}{=}` ga ugyldig MathML).
    await until("formelen over svaret", async () => (await inRow2(".cas-input-set math")) === 1);
    const shown = await b.execute(
      () =>
        document.querySelectorAll(".cas-row")[1].querySelector(".cas-input-set math")
          ?.textContent ?? "",
    );
    // textContent tar også med LaTeX-kilden i `<annotation>`, så bare begynnelsen sjekkes.
    assert.match(shown.replace(/\s/g, ""), /^a≟3/, "formelen står med ≟");
    await shotOf(".cas-row:nth-child(2)", "A2-sjekk-likhet");
  });

  it("A2b: a = 5 uten definisjon over spør «Mente du: Definer a = 5 / Likning i a»", async () => {
    // Q11 (brukerens valg 2026-12-09): et nytt navn med tall som verdi spør som x, y og z. Til
    // eleven har valgt, regnes raden som definisjon (Q12, reserven), så svaret står som før.
    await type("a = 5");
    await until("svaret a = 5", async () => /a=5/.test(await answer(1)));
    const row1 = (await b.$$(".cas-row"))[0];
    const ask = await row1.$(".cas-ask");
    await ask.waitForDisplayed();
    const text = await ask.getText();
    assert.match(text, /Mente du:/);
    assert.match(text, /Definer a = 5/);
    assert.match(text, /Likning i a/);
    await shot("A2-mente-du-a");
  });

  it("A2c: x = 5 er uklart og spør «Mente du: Definer / Likning»", async () => {
    await type("x = 5");
    const ask = await b.$(".cas-row .cas-ask");
    await ask.waitForDisplayed();
    const text = await ask.getText();
    assert.match(text, /Mente du:/);
    assert.match(text, /Definer x = 5/);
    assert.match(text, /Likning i x/);
    await shot("A2-mente-du-x");
  });

  it("A3: sletting av punktet viser meldingen med angre, og angre gir alt tilbake", async () => {
    await type("A := (1, 2)");
    await type("B := A + (1, 1)");
    await type("s := Linjestykke(A, B)");
    await until("alle tre vises", async () => (await shownRows()).join() === "1,2,3");
    const before = (await inputs()).slice(0, 3);
    await shot("A3-for");

    await (await field(1)).click();
    await (await b.$('[aria-label="Slett rad 1"]')).click();
    const toast = await b.$(".toast");
    await toast.waitForDisplayed();
    // «Slettet A og 2 objekter som bygde på det: B, s»
    const text = await toast.getText();
    assert.match(text, /Slettet A og 2 objekter som bygde på det: B, s/, text);
    assert.match(text, /Angre/);
    assert.equal(await savedRows(), 0, "punktet og de avhengige radene er borte");
    await shot("A3-melding");

    await (await toast.$(".toast-action")).click();
    await until("tre rader tilbake", async () => (await savedRows()) === 3);
    await until("alt vises igjen", async () => (await shownRows()).join() === "1,2,3");
    assert.deepEqual((await inputs()).slice(0, 3), before, "radene er som før slettingen");
    assert.equal((await b.$$("[role=alert]")).length, 0, "ingen feil etter angre");
    await shot("A3-etter-angre");
  });

  it("A4: 3D med CAS-panelet: flate og punkt fra CAS, romverktøyene i «Verktøy»", async () => {
    await assertWebviewVisible(b);
    await (await tab("3D")).click();
    await (await b.$(".space[data-quality]")).waitForExist();
    await type("z = x^2 + y^2");
    await type("P := (1, 2, 3)");
    await until("flaten er tegnet i full oppløsning", () =>
      b.execute(() => {
        const space = document.querySelector(".space");
        return space?.dataset.quality === "fine" && space.dataset.meshes === "1";
      }),
    );
    await until("begge radene vises", async () => (await shownRows()).join() === "1,2");
    assert.equal((await b.$$(".cas-row .error")).length, 0, "ingen rad har feil");
    const gl = await b.execute(() => {
      const canvas = document.querySelector(".space canvas");
      const context = canvas.getContext("webgl2") ?? canvas.getContext("webgl");
      return context ? String(context.getParameter(context.VERSION)) : null;
    });
    assert.ok(gl, "lerretet har ingen WebGL-kontekst");
    const full = await b.takeScreenshot();
    await shot("A4-rom");
    const content = await contentOf(".space canvas", full);
    console.log(`A4 lerret: ${JSON.stringify(content)}`);
    assert.ok(content.colors > 20, `lerretet har ${content.colors} farger`);
    assert.ok(
      content.share > 0.01,
      `bare ${(content.share * 100).toFixed(2)} % av lerretet avviker fra bakgrunnen`,
    );

    await (await button("Verktøy")).click();
    const dialog = await b.$(".alle-verktoy");
    await dialog.waitForDisplayed();
    const tools = await dialog.$$(".verktoyrad");
    assert.ok(tools.length >= 8, `verktøylista har ${tools.length} rader`);
    const listed = await dialog.getText();
    for (const name of ["Kule", "Plan"])
      assert.match(listed, new RegExp(name), `«${name}» står i verktøylista`);
    await shot("A4-verktoy");
  });

  it("A5: mønstermerket ved øyet: størrelse og om det er klikkbart", async () => {
    await type("A := (1, 2)");
    await type("B := (3, 4)");
    await type("f(x) := x");
    await until("alle tre vises", async () => (await shownRows()).join() === "1,2,3");
    await until("tre merker", async () => (await b.$$(".cas-row .pattern-badge")).length === 3);

    const measured = await b.execute(() =>
      [...document.querySelectorAll(".cas-row")]
        .map((row, i) => ({
          row,
          i: i + 1,
          badge: row.querySelector(".pattern-badge"),
          eye: row.querySelector(".cas-eye"),
        }))
        .filter((m) => m.badge)
        .map(({ i, badge, eye }) => {
          const r = badge.getBoundingClientRect();
          const e = eye.getBoundingClientRect();
          const hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
          return {
            row: i,
            badge: [r.width, r.height],
            eye: [e.width, e.height],
            shape: badge.dataset.patternShape,
            line: !!badge.querySelector("path[stroke-width='3']"),
            dash: badge.dataset.patternDash,
            hitInsideBadge: !!hit && badge.contains(hit),
            insideButton: !!badge.closest("button, a, [role=button], [tabindex]"),
            ariaHidden: badge.getAttribute("aria-hidden"),
            cursor: getComputedStyle(badge).cursor,
          };
        }),
    );
    for (const m of measured) {
      console.log(
        `A5 rad ${m.row}: merke ${m.badge[0]}×${m.badge[1]} CSS-piksler (${m.shape}|${m.dash}), øye ${m.eye[0]}×${m.eye[1]}, ` +
          `klikkbart: ${m.insideButton}, aria-hidden: ${m.ariaHidden}, markør: ${m.cursor}`,
      );
    }
    assert.equal(measured.length, 3);
    // Merket er bare visuelt: aria-hidden og ikke inne i en knapp. Da gjelder WCAG 2.2 2.5.8 (24×24)
    // ikke merket, men øyet ved siden av det er målet; det skal være minst 24×24.
    for (const m of measured) {
      assert.equal(m.ariaHidden, "true");
      assert.equal(
        m.insideButton,
        false,
        `merket i rad ${m.row} er klikkbart, så 24×24 gjelder: ${m.badge}`,
      );
      assert.ok(
        m.eye[0] >= 24 && m.eye[1] >= 24,
        `øyet i rad ${m.row} er ${m.eye[0]}×${m.eye[1]}, under 24×24 (2.5.8)`,
      );
    }
    // To punkter og en kurve har ulike merker (en heltrukken strek og en prikk er ikke det samme).
    assert.equal(
      new Set(measured.map((m) => `${m.line ? "strek" : "figur"}|${m.dash}|${m.shape}`)).size,
      3,
      "merkene er ulike",
    );
    assert.deepEqual(
      measured.map((m) => m.line),
      [false, false, true],
      "punktene har figur, kurven har strek",
    );
    await shot("A5-merker");
    await shotOf("ol.cas-rows", "A5-merker-utsnitt");
  });
});
