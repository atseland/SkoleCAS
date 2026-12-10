// Oppgavefanene i den ekte appen (WKWebView): hver oppgave har sin egen CAS-logg og angring, og
// arbeidsflaten bygges på nytt ved byttet. Lagring, åpning og sikkerhetskopi går gjennom
// systemets filvelger og er dekket av Rust-testene (crates/skolecas-api/tests/tasks.rs) og e2e/tasks.test.mjs.
import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { MOD, startApp } from "./app.mjs";

let app;
let b;

const until = (what, check, timeout = 30_000) =>
  b.waitUntil(check, { timeout, timeoutMsg: `ventet på: ${what}`, interval: 100 });
const tab = (name) => b.$(`//nav[@aria-label="Oppgaver"]//*[@role="tab"][normalize-space()="${name}"]`);
const field = (row) => b.$(`[aria-label="CAS-inntasting for rad ${row}"]`);
const rows = () => b.execute(() => document.querySelectorAll(".cas-row").length);
const selected = (name) =>
  until(`${name} er valgt`, async () => (await (await tab(name)).getAttribute("aria-selected")) === "true");

async function enter(text) {
  const input = await field(1);
  await input.waitForDisplayed();
  await input.setValue(text);
  await b.keys("Enter");
  await until(`raden «${text}»`, async () => (await rows()) >= 1 && (await (await field(2)).isExisting()));
}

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
    await (await b.$('button[aria-label="Ny oppgave"]')).click();
    await selected("Oppgave 2");
    await until("tom CAS-logg i den nye oppgaven", async () => (await first()) === "");
    await enter("f(x) = x + 1");

    await (await tab("Oppgave 1")).click();
    await selected("Oppgave 1");
    await until("f fra oppgave 1", async () => /x\s*\^\s*2/.test(await first()));

    await (await tab("Oppgave 2")).click();
    await selected("Oppgave 2");
    await until("f fra oppgave 2", async () => /x\s*\+\s*1/.test(await first()));
    // Tekstfeltene har sin egen angring; hurtigtasten angrer i dokumentet når ingen felt har fokus.
    await b.execute(() => document.activeElement?.blur?.());
    await b.keys([MOD, "z"]);
    await until("angringen i oppgave 2", async () => (await first()) === "");

    await (await tab("Oppgave 1")).click();
    await selected("Oppgave 1");
    await until("oppgave 1 er urørt", async () => /x\s*\^\s*2/.test(await first()));
  });

  // Dobbeltklikket når ikke fram gjennom den innebygde WebDriver-driveren; det er testet i
  // e2e/tasks.test.mjs. F2 åpner det samme navnefeltet.
  it("F2 på fanen gir oppgaven nytt navn", async () => {
    await (await tab("Oppgave 1")).click();
    await selected("Oppgave 1");
    await b.execute(() =>
      document.querySelector('nav[aria-label="Oppgaver"] [role="tab"][aria-selected="true"]')?.focus(),
    );
    await b.keys("F2");
    const name = await b.$('[aria-label="Navn på oppgaven"]');
    await name.waitForDisplayed();
    await name.setValue("Derivasjon");
    await b.keys("Enter");
    await (await tab("Derivasjon")).waitForDisplayed();
    const names = await b.execute(() =>
      [...document.querySelectorAll('nav[aria-label="Oppgaver"] [role="tab"]')].map((el) => el.textContent.trim()),
    );
    assert.deepEqual(names, ["Derivasjon", "Oppgave 2"]);
  });
});
