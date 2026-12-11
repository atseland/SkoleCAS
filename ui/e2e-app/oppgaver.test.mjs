// Oppgavefanene i den ekte appen (WKWebView): hver oppgave har sin egen CAS-logg, regneark,
// Python og angring, og arbeidsflaten bygges på nytt ved byttet. Lagring og åpning av to oppgaver
// er sjekket i pdf.test.mjs (testkroken `e2e_next_path`); sikkerhetskopien i Rust-testene
// (crates/skolecas-api/tests/tasks.rs) og e2e/tasks.test.mjs.
import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { MOD, SHOTS, startApp } from "./app.mjs";

let app;
let b;

const until = (what, check, timeout = 30_000) =>
  b.waitUntil(check, { timeout, timeoutMsg: `ventet på: ${what}`, interval: 100 });
const tab = (name) =>
  b.$(`//nav[@aria-label="Oppgaver"]//*[@role="tab"][normalize-space()="${name}"]`);
const field = (row) => b.$(`[aria-label="CAS-inntasting for rad ${row}"]`);
const rows = () => b.execute(() => document.querySelectorAll(".cas-row").length);
const selected = (name) =>
  until(
    `${name} er valgt`,
    async () => (await (await tab(name)).getAttribute("aria-selected")) === "true",
  );

async function enter(text) {
  const input = await field(1);
  await input.waitForDisplayed();
  await input.setValue(text);
  await b.keys("Enter");
  await until(
    `raden «${text}»`,
    async () => (await rows()) >= 1 && (await (await field(2)).isExisting()),
  );
}

/**
 * En motorkommando gjennom skallets kø, slik grensesnittet sender den (`call` i transport.ts).
 * Svaret kommer på en Tauri-kanal; `__CHANNEL__:<id>` er kanalens form i @tauri-apps/api 2.
 */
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
const sheetA1 = async () => (await engine("sheet_cell", { cell: "A1" })).input;
const program = async () => (await engine("python_code")).text;

/** Teksten i CAS-rad 1 i oppgaven som vises. */
const first = async () => {
  const input = await field(1);
  await input.waitForDisplayed();
  return input.getValue();
};

describe("oppgavefaner i den ekte appen", () => {
  before(
    async () => {
      app = await startApp();
      b = app.browser;
    },
    { timeout: 120_000 },
  );
  after(() => app?.stop());

  it("to oppgaver har hver sin f, og angring virker bare i den valgte", async () => {
    await selected("Oppgave 1");
    await enter("f(x) = x^2");
    await engine("sheet_set", { cell: "A1", text: "1" });
    await engine("python_set_code", { text: "print(1)" });
    await (await b.$('button[aria-label="Ny oppgave"]')).click();
    await selected("Oppgave 2");
    await until("tom CAS-logg i den nye oppgaven", async () => (await first()) === "");
    assert.equal(await sheetA1(), "", "tomt regneark i den nye oppgaven");
    assert.equal(await program(), "", "tomt Python-program i den nye oppgaven");
    await enter("f(x) = x + 1");
    await engine("sheet_set", { cell: "A1", text: "2" });
    await engine("python_set_code", { text: "print(2)" });

    await (await tab("Oppgave 1")).click();
    await selected("Oppgave 1");
    await until("f fra oppgave 1", async () => /x\s*\^\s*2/.test(await first()));
    assert.equal(await sheetA1(), "1", "regnearket i oppgave 1");
    assert.equal(await program(), "print(1)", "Python i oppgave 1");

    await (await tab("Oppgave 2")).click();
    await selected("Oppgave 2");
    await until("f fra oppgave 2", async () => /x\s*\+\s*1/.test(await first()));
    assert.equal(await sheetA1(), "2", "regnearket i oppgave 2");
    assert.equal(await program(), "print(2)", "Python i oppgave 2");
    // Tekstfeltene har sin egen angring; hurtigtasten angrer i dokumentet når ingen felt har fokus.
    await b.execute(() => document.activeElement?.blur?.());
    // Regnearkcellen er det siste steget og angres først; Python er ikke et angresteg.
    await b.keys([MOD, "z"]);
    await until("angret regnearket i oppgave 2", async () => (await sheetA1()) === "");
    await b.keys([MOD, "z"]);
    await until("angringen i oppgave 2", async () => (await first()) === "");

    await (await tab("Oppgave 1")).click();
    await selected("Oppgave 1");
    await until("oppgave 1 er urørt", async () => /x\s*\^\s*2/.test(await first()));
    assert.equal(await sheetA1(), "1", "regnearket i oppgave 1 etter angringen i oppgave 2");
  });

  // Den innebygde driveren lager ikke `dblclick` av `doubleClick()` (målt), så hendelsen sendes
  // direkte; resten (feltet, fokus, tastene) går som for brukeren. Skjermbildet viser feltet.
  it("dobbeltklikk gir oppgaven nytt navn", async () => {
    await b.execute(() =>
      document
        .querySelector('nav[aria-label="Oppgaver"] [role="tab"][aria-selected="true"]')
        .dispatchEvent(new MouseEvent("dblclick", { bubbles: true })),
    );
    await until("navnefeltet har fokus", () =>
      b.execute(() => document.activeElement?.getAttribute("aria-label") === "Navn på oppgaven"),
    );
    mkdirSync(SHOTS, { recursive: true });
    writeFileSync(
      path.join(SHOTS, "oppgavenavn.png"),
      Buffer.from(await b.takeScreenshot(), "base64"),
    );
    await b.keys([MOD, "a"]);
    await b.keys("Derivasjon");
    await b.keys("Enter");
    await (await tab("Derivasjon")).waitForExist();
    const names = await b.execute(() =>
      [...document.querySelectorAll('nav[aria-label="Oppgaver"] [role="tab"]')].map((el) =>
        el.textContent.trim(),
      ),
    );
    assert.deepEqual(names, ["Derivasjon", "Oppgave 2"]);
  });

  // ⌥D gir ∂ som tegn på Mac; tasten (`KeyD`) avgjør (P6). Oppgave 1 (nå «Derivasjon») har
  // f på rad 1, så merket kommer på rad 2, og feltet nederst blir tomt igjen.
  it("Alt+D setter inn neste deloppgavemerke, og ∂ skrives ikke", async () => {
    const composer = await field(2);
    await composer.waitForDisplayed();
    await composer.click();
    await b.keys(["Alt", "d"]);
    await until(
      "merket a) på rad 2",
      async () => (await rows()) === 2 && (await (await field(2)).getValue()) === "a)",
    );
    await until("knappen viser b)", () =>
      b.execute(() =>
        document.querySelector(".cas-new-subtask")?.textContent?.startsWith("Ny deloppgave b)"),
      ),
    );
    assert.equal(await (await field(3)).getValue(), "", "ingen ∂ i feltet nederst");
    assert.ok(
      await b.execute(() => !!document.querySelector(".cas-row.cas-merke")),
      "merket er en overskrift",
    );
  });

  // Besvarelsen (B9 fase 3): panelet åpnes fra toppfeltet, svaret skrives uten at feltet forlates,
  // og står der etter et oppgavebytte. Prikken på fanen følger svaret.
  it("besvarelsen åpnes, og svaret overlever et oppgavebytte", async () => {
    const dot = (name) =>
      b.execute(
        (name) =>
          [...document.querySelectorAll('nav[aria-label="Oppgaver"] [role="tab"]')]
            .find((el) => el.textContent.trim() === name)
            ?.querySelector(".task-missing") != null,
        name,
      );
    await until("prikk på fanen med a) uten svar", () => dot("Derivasjon"));
    await (await b.$("button=Besvarelse")).click();
    const answer = await b.$('textarea[aria-label="Svar på a)"]');
    await answer.waitForDisplayed();
    await answer.click();
    await b.keys("Ingen svar ennå");
    await (await tab("Oppgave 2")).click();
    await selected("Oppgave 2");
    await (await tab("Derivasjon")).click();
    await selected("Derivasjon");
    const back = await b.$('textarea[aria-label="Svar på a)"]');
    await until("svaret står i feltet", async () => (await back.getValue()) === "Ingen svar ennå");
    assert.equal(await dot("Derivasjon"), false, "ingen prikk når a) har svar");
    // Panelets lesinger fra oppgaven som ble forlatt, gir ingen feilmelding.
    assert.equal(
      await b.execute(() => document.body.innerText.includes("byttet før endringen")),
      false,
      "ingen melding om oppgavebytte",
    );
    mkdirSync(SHOTS, { recursive: true });
    writeFileSync(
      path.join(SHOTS, "besvarelse.png"),
      Buffer.from(await b.takeScreenshot(), "base64"),
    );
  });
});
