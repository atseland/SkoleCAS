// Besvarelsen som PDF i den ekte appen (docs/besvarelse.md, fase 4): «Eksporter PDF …» skriver ut
// gjennom webviewen (WKWebView på macOS, WebView2 på Windows) til fila testkroken gir. PDF-en leses
// i node (pdf.mjs), så samme test kan kjøres i Windows-VM-en (windows/kjor.sh). Den samme kroken
// gir lagring og åpning av en fil med to oppgaver, og at en fil i format 2 avvises.
import assert from "node:assert/strict";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { after, before, describe, it } from "node:test";
import { SHOTS, startApp } from "./app.mjs";
import { isA4, readPdf } from "./pdf.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
let app;
let b;
let out;

const until = (what, check, timeout = 60_000) =>
  b.waitUntil(check, { timeout, timeoutMsg: `ventet på: ${what}`, interval: 100 });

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

/** Neste fil-dialog svarer `file` (testkroken `e2e_next_path`, bare i debug-bygget). */
const nextPath = (file) =>
  b.execute((path) => window.__TAURI_INTERNALS__.invoke("e2e_next_path", { path }), file);

/**
 * En filkommando i skallet: `{ ok }` eller `{ refused }` (feilen som JSON). Ikke `error`: et svar
 * med den nøkkelen tolker WebDriver som en feil og prøver på nytt, og da ville neste dialog vært
 * den ekte.
 */
const file = (command, args = {}) =>
  b.execute(
    (command, args) =>
      window.__TAURI_INTERNALS__.invoke("file", { command, args }).then(
        (ok) => ({ ok }),
        (error) => ({ refused: JSON.stringify(error) }),
      ),
    command,
    args,
  );

const tab = (name) =>
  b.$(`//nav[@aria-label="Oppgaver"]//*[@role="tab"][normalize-space()="${name}"]`);
const button = (name) => b.$(`//button[normalize-space()="${name}"]`);

/** Raden `text` sist i CAS i oppgaven som er valgt. */
async function row(text) {
  const n = (await engine("cas_rows")).length + 1;
  await engine("cas_eval", { row: n, text, mode: "exact" });
}

const inputs = async () => (await engine("cas_rows")).map((r) => r.input);

describe("besvarelsen som PDF i den ekte appen", () => {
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

  it("«Eksporter PDF …» gir A4-sider med topptekst, svar og vedlegg, uten bilder og uten knapper", async () => {
    await until(
      "Oppgave 1",
      async () => (await (await tab("Oppgave 1")).getAttribute("aria-selected")) === "true",
    );
    for (const text of ["a)", "2 + 3", "A := (1, 2)", "b)", "x^2 = 4"]) await row(text);
    await engine("answer_set", { letter: "a", text: "Summen er fem, skrevet med æøå." });
    await (await b.$('button[aria-label="Ny oppgave"]')).click();
    await until(
      "Oppgave 2",
      async () => (await (await tab("Oppgave 2")).getAttribute("aria-selected")) === "true",
    );
    for (const text of ["a)", "1 + 1"]) await row(text);
    await engine("delivery_set_header", {
      candidate: "1234",
      subject: "Matematikk 1T",
      date: "10.12.2026",
    });
    await engine("delivery_set_log", { attached: true });

    const target = path.join(out, "besvarelse.pdf");
    await nextPath(target);
    await (await button("Eksporter PDF …")).click();
    await until("PDF-fila", async () => existsSync(target) && statSync(target).size > 0);
    await until("kvitteringen", async () =>
      (await b.$("body").getText()).includes("PDF-en er lagret"),
    );
    // Til å se på etterpå, som skjermbildene.
    mkdirSync(SHOTS, { recursive: true });
    copyFileSync(target, path.join(SHOTS, "besvarelse.pdf"));
    const { pages } = await readPdf(target);
    // Oppgave 1, oppgave 2 og vedlegget, hver fra ny side.
    assert.equal(pages.length, 3, pages.map((p) => p.text).join("\n---\n"));
    for (const [n, page] of pages.entries()) {
      assert.ok(isA4(page), `side ${n + 1}: ${page.width}×${page.height}`);
      assert.match(page.text, /Kandidat 1234 · Matematikk 1T/, `toppteksten på side ${n + 1}`);
      assert.match(page.text, new RegExp(`side ${n + 1}`));
      assert.equal(page.images, 0, `side ${n + 1} har bilder; matten skal være tekst`);
      assert.doesNotMatch(page.text, /Eksporter|Forhåndsvis|Arbeid/, "ingen knapper i PDF-en");
    }
    // a) har en figur (punktet A). Den skrives ut som vektorgrafikk (ingen bilder, se over) med
    // aksetekstene og punktnavnet som egne tekstbiter. I CAS-radene kommer ikke variablene ut som
    // tekst på macOS (`A` leses som `!`, docs/gjenstar.md), så en «A» for seg er figurens.
    for (const label of ["x", "y", "A"]) {
      assert.ok(
        pages[0].items.includes(label),
        `figuren til a): «${label}» i ${JSON.stringify(pages[0].items)}`,
      );
    }
    assert.ok(
      pages[0].items.some((item) => /^[-−]2$/.test(item)),
      "figuren til a): et tall på aksen",
    );
    assert.match(pages[0].text, /Summen er fem, skrevet med æøå\./);
    assert.match(pages[0].text, /\(ikke besvart\)/);
    assert.match(pages[1].text, /Oppgave 2/);
    assert.match(pages[2].text, /Vedlegg: CAS-logg/);
  });

  it("lagrer to oppgaver og åpner dem igjen, med toppteksten", async () => {
    const saved = path.join(out, "to oppgaver.skcas");
    await nextPath(saved);
    assert.deepEqual(await file("save", { saveAs: true }), { ok: { done: true } });
    await engine("new_document");
    await nextPath(saved);
    assert.deepEqual(await file("open", { path: null }), { ok: { done: true } });

    const tasks = (await engine("task_list")).tasks;
    assert.deepEqual(
      tasks.map((t) => t.name),
      ["Oppgave 1", "Oppgave 2"],
    );
    await engine("task_select", { id: tasks[0].id });
    assert.deepEqual(await inputs(), ["a)", "2 + 3", "A := (1, 2)", "b)", "x^2 = 4"]);
    await engine("task_select", { id: tasks[1].id });
    assert.deepEqual(await inputs(), ["a)", "1 + 1"]);
    const view = await engine("delivery_view");
    assert.deepEqual(view.header, {
      candidate: "1234",
      subject: "Matematikk 1T",
      date: "10.12.2026",
    });
    assert.equal(view.casLogAttached, true);
  });

  it("en fil i format 2 avvises med file.formatTooOld", async () => {
    await nextPath(path.join(here, "data", "format-2.0.skcas"));
    const { ok, refused } = await file("open", { path: null });
    assert.equal(ok, undefined);
    assert.match(refused, /"file\.invalid"/);
    assert.match(refused, /"file\.formatTooOld"/);
  });
});
