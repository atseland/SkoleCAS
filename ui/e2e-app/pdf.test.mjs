// PDF-eksport av besvarelsen i den ekte appen (docs/besvarelse.md, fase 4).
import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { after, before, describe, it } from "node:test";
import { startApp } from "./app.mjs";
import { isA4, readPdf } from "./pdf.mjs";

let app;
let b;
let out;

/** En motorkommando gjennom skallets kø, som i oppgaver.test.mjs. */
const engine = (command, args = {}) =>
  b.execute(
    (command, args) =>
      new Promise((resolve, reject) => {
        const tauri = window.__TAURI_INTERNALS__;
        const id = tauri.transformCallback((raw) => {
          if ("end" in raw) return;
          const m = raw.message;
          if (m.error != null) reject(new Error(JSON.stringify(m.error)));
          else resolve(m.ok ?? null);
        });
        tauri.invoke("engine", { command, args, reply: `__CHANNEL__:${id}` }).catch(reject);
      }),
    command,
    args,
  );

/** En filkommando, med `path` som svar i neste fil-dialog (testkroken i debug-bygget). */
const file = (command, args, path) =>
  b.execute(
    async (command, args, path) => {
      const tauri = window.__TAURI_INTERNALS__;
      await tauri.invoke("e2e_next_path", { path });
      return tauri.invoke("file", { command, args });
    },
    command,
    args,
    path,
  );

describe("PDF i den ekte appen", () => {
  before(
    async () => {
      out = mkdtempSync(path.join(tmpdir(), "skolecas-pdf-"));
      app = await startApp();
      b = app.browser;
    },
    { timeout: 120_000 },
  );
  after(async () => {
    await app?.stop();
    if (out) rmSync(out, { recursive: true, force: true });
  });

  it("sonde: tre A4-bokser blir nøyaktig tre A4-sider", async () => {
    await b.execute(() => {
      const style = document.createElement("style");
      style.textContent = `
        @page { size: A4; margin: 0 }
        @media print {
          html, body { margin: 0 !important; padding: 0 !important; height: auto !important; overflow: visible !important }
          body > :not(#probe) { display: none !important }
        }
        #probe .box { width: 210mm; height: 297mm; box-sizing: border-box; border: 4px solid black; break-after: page; font: 24px serif }
        #probe .box:last-child { break-after: auto }`;
      const probe = document.createElement("div");
      probe.id = "probe";
      probe.innerHTML = [1, 2, 3].map((n) => `<div class="box">Side ${n} æøå</div>`).join("");
      document.head.append(style);
      document.body.append(probe);
    });
    const { revision } = await engine("delivery_view");
    const target = path.join(out, "sonde.pdf");
    assert.deepEqual(await file("export_pdf", { revision }, target), { done: true });
    const { pages } = await readPdf(target);
    console.log(pages.map((p) => `${p.width}x${p.height} «${p.text}»`).join("\n"));
    assert.equal(pages.length, 3);
    for (const page of pages) assert.ok(isA4(page), `${page.width}×${page.height}`);
    assert.match(pages[2].text, /Side 3 æøå/);
  });
});
