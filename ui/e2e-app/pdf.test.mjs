// Fase 0 i docs/besvarelse.md: lagre én A4-side som PDF fra den ekte appen, uten utskriftsdialogen.
// Siden har en CAS-rad slik appen tegner den, figuren fra motorens SVG-eksport (`render_svg`, samme
// som `export_svg`) og norsk tekst. Kommandoen `pdf_check` finnes bare med featuren `e2e-webdriver`
// (src-tauri/src/pdf_check.rs). PDF-ene havner i skjermbilder/ og sjekkes med pdffonts/pdftotext.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, readFileSync, rmSync, statSync } from "node:fs";
import path from "node:path";
import { after, before, describe, it } from "node:test";
import { startApp, SHOTS } from "./app.mjs";

let app;
let b;

const until = (what, check, timeout = 30_000) =>
  b.waitUntil(check, { timeout, timeoutMsg: `ventet på: ${what}`, interval: 100 });
const field = (row) => b.$(`[aria-label="CAS-inntasting for rad ${row}"]`);

const TEXT = "Svar a): Grafen skjærer x-aksen i to punkter. Æ Ø Å æ ø å – «sjø» og «blåbær».";

async function enter(row, input) {
  const el = await field(row);
  await el.waitForDisplayed();
  await el.setValue(input);
  await b.keys("Enter");
  await until(`svar i rad ${row}`, () =>
    b.execute((n) => !!document.querySelectorAll(".cas-row")[n - 1]?.querySelector("output math"), row),
  );
}

/** Vent til filen finnes og størrelsen står stille (utskriften skrives i bakgrunnen). */
async function settled(file) {
  let last = -1;
  await until(`PDF-en ${path.basename(file)}`, () => {
    if (!existsSync(file)) return false;
    const size = statSync(file).size;
    const still = size > 0 && size === last;
    last = size;
    return still;
  }, 60_000);
  const bytes = readFileSync(file);
  assert.equal(bytes.subarray(0, 5).toString(), "%PDF-");
  return bytes;
}

describe("PDF fra webviewen (fase 0)", () => {
  before(
    async () => {
      app = await startApp();
      b = app.browser;
      mkdirSync(SHOTS, { recursive: true });
    },
    { timeout: 120_000 },
  );
  after(() => app?.stop());

  it("bygger siden: CAS-rad, SVG-figur og æøå", async () => {
    await enter(1, "sqrt(8)/6 + 1/4");
    await enter(2, "f(x) = x^2 - 2");
    const svg = await b.executeAsync((done) => {
      const ipc = window.__TAURI_INTERNALS__;
      const id = ipc.transformCallback((raw) => {
        if (raw && "message" in raw) done(raw.message?.ok ?? `feil: ${JSON.stringify(raw.message?.error)}`);
      });
      const viewport = { xmin: -4, xmax: 4, ymin: -3, ymax: 5, widthPx: 480, heightPx: 360 };
      ipc
        .invoke("engine", { command: "render_svg", args: { view: "graphics", viewport, scale: 1 }, reply: `__CHANNEL__:${id}` })
        .catch((e) => done(`feil: ${String(e)}`));
    });
    assert.match(svg, /^<svg /, svg.slice(0, 200));

    const output = await b.execute(
      (svgText, text) => {
        const style = document.createElement("style");
        style.textContent = `
          #pdf-side { position: absolute; inset: 0 auto auto 0; z-index: 99999; box-sizing: border-box;
            width: 210mm; height: 297mm; padding: 20mm; background: #fff; color: #000; }
          #pdf-side h1 { font: 700 20pt var(--font-display, inherit); margin: 0 0 6mm; }
          #pdf-side .cas-row { margin: 4mm 0; }
          #pdf-side svg { display: block; width: 120mm; height: auto; margin: 6mm 0; }
          #pdf-side-2 { display: none; }
          @page { size: A4; margin: 0; }
          @media print {
            html, body { height: auto !important; overflow: visible !important; background: #fff !important; }
            body > *:not(#pdf-side):not(#pdf-side-2) { display: none !important; }
            #pdf-side { position: static; }
            #pdf-side-2 { display: block; break-before: page; padding: 20mm; }
            * { print-color-adjust: exact; -webkit-print-color-adjust: exact; }
            #pdf-side math, #pdf-side math * { background: none !important; outline: none !important;
              box-shadow: none !important; border: 0 !important; }
          }`;
        document.head.append(style);
        const page = document.createElement("div");
        page.id = "pdf-side";
        const h1 = document.createElement("h1");
        h1.textContent = "Oppgave 1 – prøveside";
        const row = document.querySelectorAll(".cas-row")[0].cloneNode(true);
        // Knappene i raden (slett, egenskaper …) hører ikke hjemme i besvarelsen.
        for (const el of row.querySelectorAll("button, .cas-side")) el.remove();
        const figure = document.createElement("div");
        figure.innerHTML = svgText;
        const p = document.createElement("p");
        p.textContent = text;
        page.append(h1, row, figure, p);
        const second = document.createElement("div");
        second.id = "pdf-side-2";
        second.textContent = "Side 2: vedlegg (sideskift med break-before).";
        document.body.append(page, second);
        return row.querySelector("output")?.outerHTML.slice(0, 3000);
      },
      svg,
      TEXT,
    );
    console.log(`svaret: ${output}`);
    const ready = await b.executeAsync((done) => document.fonts.ready.then(() => done(document.fonts.status)));
    assert.equal(ready, "loaded");
    // Markering fra inntastingen og fokus gir ellers merker i PDF-en.
    const shown = await b.execute(() => {
      document.activeElement?.blur();
      getSelection()?.removeAllRanges();
      const top = [...document.querySelectorAll(":popover-open, dialog[open]")];
      return [...document.body.children, ...top].map((e) => `${e.tagName}#${e.id}.${e.className}`);
    });
    console.log(`body: ${shown.join(" | ")}`);
  });

  for (const mode of process.platform === "darwin" ? ["print", "capture"] : ["print"]) {
    it(`lagrer PDF uten dialog (${mode})`, async () => {
      const file = path.join(SHOTS, `fase0-${mode}.pdf`);
      rmSync(file, { force: true });
      const rect = await b.execute(() => {
        const r = document.getElementById("pdf-side").getBoundingClientRect();
        return [r.x, r.y, r.width, r.height];
      });
      await b.executeAsync(
        (file, mode, rect, done) =>
          window.__TAURI_INTERNALS__
            .invoke("pdf_check", { path: file, mode, rect })
            .then(() => done(null), (e) => done(String(e))),
        file,
        mode,
        rect,
      );
      const bytes = await settled(file);
      console.log(`${mode}: ${file} (${bytes.length} byte), rect ${rect.map((n) => n.toFixed(1)).join(" ")}`);
    });
  }
});
