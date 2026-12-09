// Testoppsett: den ekte motoren bak en lokal testserver og en hodeløs nettleser. All inndata går til
// den hodeløse siden; ingenting sendes til skrivebordet.
//
// Nettleseren er Chromium, eller WebKit (nærmest WKWebView, som appen bruker på macOS) når
// E2E_BROWSER=webkit. Begge er de playwright-core forventer
// (`pnpm exec playwright-core install chromium webkit`); CHROME_PATH peker ellers på en Chrome.
//
// Ingen test venter et fast antall millisekunder. Det ventes på motoren (`until`), på det som
// vises (Playwrights lokatorer) og på at grensesnittet er ledig (`idle`).
//
// Miljøvariabler: E2E_CPU_THROTTLE bremser siden så mange ganger (bare Chromium), E2E_SERVER_BIN
// peker på en ferdig bygget testserver (brukt av stress.mjs), E2E_TRACE=0 slår av trace ved feil.
//
// Trace: hver test tas opp med Playwrights tracing, og opptaket lagres i ui/e2e-traces/ bare når
// testen feiler (docs/TESTING.md sier hvordan det åpnes).
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { createRequire } from "node:module";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { chromium, webkit } from "playwright-core";

const ui = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const root = resolve(ui, "..");

const AXE = readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8");

/** Legg axe inn i siden. `evaluate` går utenom sidens CSP; `addScriptTag` gir et inline-skript
 * som CSP-en (`script-src 'self'`) stopper. */
export async function injectAxe(page) {
  if (!(await page.evaluate(() => "axe" in window))) await page.evaluate(AXE);
}

/** Utgangsutsnittet i grafikkvisningen: origo midt i, 60 piksler per enhet. */
const SCALE = 60;

/** Utsnittet testene spør motoren om tegnelisten i. */
export const VIEWPORT = { xmin: -8, xmax: 8, ymin: -6, ymax: 6, widthPx: 960, heightPx: 720 };

export function near(actual, expected, slack = 1e-6) {
  assert.ok(Math.abs(actual - expected) < slack, `${actual} != ${expected}`);
}

/** Tallene i koordinatene til et punkt eller en vektor. */
export const coordinates = (object) =>
  (object.decimalValue?.text ?? object.text.replace(/^.*= /, ""))
    .replace(/^\(|\)$/g, "")
    .split(/[,;] /)
    .map(Number);

/** Lengste ventetid. Romslig, så en travel maskin ikke feller en test. */
const TIMEOUT = 30_000;

/** Trace tas bare opp i en testprosess fra `node --test` (ikke i skjermbilde- og stresskriptene). */
const TRACE = process.env.E2E_TRACE !== "0" && process.env.NODE_TEST_CONTEXT !== undefined;
const TRACES = join(ui, "e2e-traces");
/** `settle` for hvert testoppsett som er i gang, og testen (node:test-konteksten) som går nå. */
const live = new Set();
let running;
if (TRACE) {
  const { beforeEach } = await import("node:test");
  // Testen før gjøres opp her og ikke i en afterEach: feiler en afterEach i testfila (f.eks. «feil i
  // konsollen»), hoppes de neste over. Denne kroken går før testfilas beforeEach, som lukker siden.
  // Den siste testen gjøres opp i `stop`.
  beforeEach(async (test) => {
    for (const settle of live) await settle(running);
    running = test;
  });
}

/** Filnavnet til en trace: testfila og hele testnavnet. */
function traceFile(test) {
  const file = basename(process.argv[1] ?? "e2e", ".test.mjs");
  const browser = BROWSER === "chromium" ? "" : `-${BROWSER}`;
  const name = `${file}-${test.fullName ?? test.name}`.replace(/[^\p{L}\p{N}._-]+/gu, "-").slice(0, 150);
  return join(TRACES, `${name}${browser}.zip`);
}

/** WebKits melding om et kall som ble avbrutt fordi siden forlates. */
const CANCELLED = /^(Error: )?Fetch API cannot load .*\/rpc due to access control checks/;

export function buildServer() {
  const built = spawnSync(
    "cargo",
    ["build", "-p", "skolecas-api", "--example", "e2e_server", "--message-format=json"],
    { cwd: root, encoding: "utf8", maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "inherit"] },
  );
  if (built.status !== 0) throw new Error("kunne ikke bygge testserveren");
  const binary = built.stdout
    .split("\n")
    .filter((line) => line.includes('"e2e_server"'))
    .map((line) => JSON.parse(line).executable)
    .find(Boolean);
  if (!binary) throw new Error("fant ikke testserveren etter bygging");
  return binary;
}

/** Nettleseren testene går i. */
export const BROWSER = process.env.E2E_BROWSER || "chromium";

/**
 * Hvor langt et klikk i grafikkfeltet kan havne fra målet, i enheter: WebKit oppgir pekeren i hele
 * piksler, så der er det opptil halvannen piksel.
 */
export const CLICK_ERROR = BROWSER === "webkit" ? 1.5 / SCALE : 1e-6;

function launch(args) {
  if (BROWSER === "webkit") return webkit.launch({ headless: true });
  if (BROWSER !== "chromium") throw new Error(`ukjent nettleser «${BROWSER}»`);
  return chromium.launch({
    headless: true,
    executablePath: process.env.CHROME_PATH || undefined,
    args,
  });
}

// WebGL i programvare, så 3D-testene ikke avhenger av en grafikkprosessor.
export const GL = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];

/** `args` er flagg til Chromium; andre nettlesere får dem ikke. */
export async function start({ args = [] } = {}) {
  const binary = process.env.E2E_SERVER_BIN || buildServer();
  const work = mkdtempSync(join(tmpdir(), "skolecas-e2e-"));
  // Port 0: hver server får sin egen ledige port, så flere arbeidstrær kan teste samtidig.
  // E2E_DIST lar to agenter i samme mappe teste hvert sitt bygg (`vite build --outDir`).
  const dist = process.env.E2E_DIST ?? join(ui, "dist");
  const server = spawn(binary, ["--dist", dist, "--work", work], {
    stdio: ["pipe", "pipe", "inherit"],
  });
  let browser;
  let context;
  let page;
  let media = {};
  const errors = [];
  /** Tas konteksten opp nå? Testen som gikk da oppsettet startet, hører ikke til det. */
  let tracing = false;
  const born = running;

  /**
   * Avslutt opptaket for `test`: lagre det hvis testen feilet, ellers kast det, og ta opp videre i
   * samme kontekst. En trace skal aldri felle en test, så feil her svelges.
   */
  async function settle(test) {
    if (!tracing || !test || test === born) return;
    tracing = false;
    try {
      const path = test.passed ? undefined : traceFile(test);
      if (path) mkdirSync(TRACES, { recursive: true });
      await context.tracing.stopChunk({ path });
      if (path) console.log(`trace: ${path}`);
      await context.tracing.startChunk();
      tracing = true;
    } catch {
      // Konteksten er lukket eller tracing er ikke i gang.
    }
  }

  live.add(settle);

  async function stop() {
    live.delete(settle);
    await settle(running);
    try {
      await browser?.close();
    } finally {
      // Serveren avslutter når standard inn lukkes; gjør den ikke det, drepes den.
      if (server.pid !== undefined && server.exitCode === null && server.signalCode === null) {
        const exited = once(server, "exit");
        server.stdin.end();
        const kill = setTimeout(() => server.kill("SIGKILL"), 5000);
        await exited;
        clearTimeout(kill);
      }
      rmSync(work, { recursive: true, force: true });
    }
  }

  /** En ny nettleserkontekst: tomt lager, ingen tidtakere eller kall fra før. */
  async function open() {
    context = await browser.newContext({
      viewport: { width: 1440, height: 900 },
      locale: "nb-NO",
      colorScheme: "light",
    });
    if (TRACE) {
      tracing = await context.tracing.start({ screenshots: true, snapshots: true }).then(
        () => true,
        () => false,
      );
    }
    page = await context.newPage();
    page.setDefaultTimeout(TIMEOUT);
    await page.emulateMedia(media);
    // Et avbrutt kall er bare ventet når siden faktisk forlates rett etterpå.
    let cancelled = [];
    const report = (text) => {
      errors.push(text);
      if (BROWSER === "webkit" && CANCELLED.test(text)) cancelled.push({ text, at: Date.now() });
    };
    page.on("pageerror", (e) => report(String(e)));
    page.on("console", (m) => m.type() === "error" && report(m.text()));
    const current = page;
    page.on("framenavigated", (frame) => {
      if (frame !== current.mainFrame()) return;
      for (const { text, at } of cancelled) {
        const found = errors.indexOf(text);
        if (found >= 0 && Date.now() - at < 1000) errors.splice(found, 1);
      }
      cancelled = [];
    });
    const throttle = Number(process.env.E2E_CPU_THROTTLE || 1);
    // Bremsingen går gjennom DevTools-protokollen, som bare Chromium har.
    if (throttle > 1 && BROWSER === "chromium") {
      const cdp = await context.newCDPSession(page);
      await cdp.send("Emulation.setCPUThrottlingRate", { rate: throttle });
    }
  }

  let url;
  try {
    url = await new Promise((done, failed) => {
      server.once("error", failed);
      server.once("exit", (code) => failed(new Error(`testserveren avsluttet (${code})`)));
      createInterface({ input: server.stdout }).on("line", (line) => {
        if (line.startsWith("listening ")) done(line.slice("listening ".length));
      });
    });
    browser = await launch(args);
    await open();
  } catch (error) {
    await stop();
    throw error;
  }

  /** Kall en kommando i motoren utenom grensesnittet. */
  async function rpc(command, args = {}) {
    const response = await fetch(`${url}/rpc`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ command, args }),
    });
    const reply = await response.json();
    // Motorens feil er en kode med parametre; meldingen er teksten på bokmål.
    if (reply.error !== undefined) {
      throw Object.assign(new Error(reply.error.message), { error: reply.error });
    }
    return reply.ok;
  }

  const objects = () => rpc("objects");
  const named = async (name) => (await objects()).find((o) => o.name === name);

  /**
   * Vent til grensesnittet er ledig: ingen kall eller utsatte sendinger underveis, og skjermen
   * tegnet (`window.__skolecasIdle`, se ui/src/transport.ts).
   */
  async function idle(timeout = TIMEOUT) {
    const deadline = Date.now() + timeout;
    const left = () => Math.max(1, deadline - Date.now());
    for (;;) {
      try {
        await page.waitForFunction(() => window.__skolecasIdle, null, { timeout: left() });
        await page.evaluate(
          (ms) =>
            Promise.race([
              window.__skolecasIdle(),
              new Promise((_, failed) =>
                setTimeout(() => failed(new Error("grensesnittet ble ikke ledig")), ms),
              ),
            ]),
          left(),
        );
        return;
      } catch (error) {
        // Siden lastes på nytt mens det ventes; da ventes det på den nye.
        const navigated = /context was destroyed|navigation/i.test(String(error));
        if (!navigated || Date.now() >= deadline) throw error;
      }
    }
  }

  /**
   * Vent til `probe` gir noe sant, og til grensesnittet har tatt igjen: motoren er ofte foran
   * det som vises.
   */
  async function until(probe, what) {
    const deadline = Date.now() + TIMEOUT;
    for (;;) {
      let result;
      let failure;
      try {
        result = await probe();
      } catch (error) {
        failure = error;
      }
      if (result) {
        await idle();
        return result;
      }
      if (Date.now() > deadline) throw new Error(`ventet forgjeves på ${what}`, { cause: failure });
      await new Promise((done) => setTimeout(done, 30));
    }
  }

  const canvas = () => page.locator(".graphics canvas").first();

  /** Skjermpunktet til et punkt i koordinatsystemet, med utgangsutsnittet. */
  async function screen(x, y) {
    await idle();
    // Under 900 px ruller siden; flaten må være i synet for at musen treffer.
    await canvas().scrollIntoViewIfNeeded();
    const box = await canvas().boundingBox();
    return [box.x + box.width / 2 + x * SCALE, box.y + box.height / 2 - y * SCALE];
  }

  async function click(x, y) {
    const [sx, sy] = await screen(x, y);
    await page.mouse.move(sx, sy);
    await page.mouse.click(sx, sy);
    await idle();
  }

  /**
   * Dra fra `from` til `to`. Motoren får bare det nyeste pekerstedet når den henger etter; med
   * `every` ventes det på den etter hvert steg, så alle stedene når fram.
   */
  async function drag(from, to, { every = false } = {}) {
    const start = await screen(...from);
    const end = await screen(...to);
    await page.mouse.move(...start);
    await idle();
    await page.mouse.down();
    // Motoren spørres om hva som ligger under pekeren; bevegelser før svaret går tapt.
    await idle();
    if (every) {
      for (let i = 1; i <= 8; i++) {
        await page.mouse.move(...start.map((v, axis) => v + ((end[axis] - v) * i) / 8));
        await idle();
      }
    } else await page.mouse.move(...end, { steps: 8 });
    await page.mouse.up();
    await idle();
  }

  /** Står Utforsk framme? Den finnes bare i 3D (til 3D får CAS-panelet, bølge 3 i docs/en-flate.md). */
  const explore = async () => (await page.locator(".panel-algebra").count()) > 0;
  /** Inntastingen nederst: i CAS-loggen, eller i Utforsk i 3D (de står aldri framme samtidig). */
  const field = () => page.locator("#cas-ny, #panel-algebra .komponist input");
  /**
   * Teksten i den siste feilen fra inntastingen: i feilkortet under feltet (CAS eller Utforsk i 3D),
   * eller i raden CAS lagret med feilen (en utregning motoren ikke får til, lagres som feilrad).
   */
  const inputError = () =>
    page
      .locator('[id^="cas-error-"] .feil-innhold > p:first-child, #algebra-error .feil-innhold > p:first-child, #panel-cas .cas-row p.error')
      .last();

  /**
   * Skriv en inntasting og vent til den er godtatt: i Utforsk i 3D, ellers som en ny rad i
   * CAS-loggen (`casType`, som feiler om raden avvises). I CAS blir rene tall, matriser og
   * tallister ikke objekter ved Enter; definerer raden et navn, vises den derfor med øyet, så
   * navnet blir et objekt slik det ble i Utforsk og testene kan lese det med `named`.
   */
  async function type(text) {
    await idle();
    if (!(await explore())) {
      const row = await casType(text);
      const saved = (await casRows())[row - 1];
      if (saved?.defines && !saved.shown && !saved.error && (await casEye(row).count())) {
        await casShow(row);
      }
      return;
    }
    const field = page.getByRole("combobox", { name: "Inntasting" });
    await field.fill(text);
    // Forslagslisten kommer etter en kort pause, og tar da Enter; ventes den inn, er det avgjort.
    await idle();
    await field.press("Enter");
    await until(async () => (await field.inputValue()) === "", `at «${text}» ble godtatt`);
  }

  /**
   * Skriv en inntasting med navn som ikke er definert: den avvises, og knappen i feilen lager
   * gliderne og objektet. Gir teksten på knappen.
   */
  async function typeWithSliders(text) {
    await idle();
    if (!(await explore())) return casTypeWithSliders(text);
    const field = page.getByRole("combobox", { name: "Inntasting" });
    await field.fill(text);
    await idle();
    await field.press("Enter");
    const button = page.locator("#algebra-error").getByRole("button", { name: /^Lag glider/ });
    await button.waitFor({ timeout: 10_000 });
    const label = await button.textContent();
    await button.click();
    await until(async () => (await field.inputValue()) === "", `at «${text}» ble godtatt med glidere`);
    return label;
  }

  async function press(button) {
    await idle();
    await button.click();
    await idle();
  }
  /** Fanene i toppfeltet: arbeidsområdene. Ordet «Arbeidsområde» er navnet på listen på bokmål. */
  const tabs = () => page.getByRole("tablist", { name: /^(Arbeidsområde|Workspace)$/ });
  const app = (name) => press(tabs().getByRole("tab", { name, exact: true }));
  /**
   * Velg et verktøy: fra kolonnen i CAS når det står der, ellers fra «Alle verktøy», som åpnes fra
   * kolonnen (CAS) eller fra «Verktøy» i korthodet (3D).
   */
  const tool = async (name) => {
    await idle();
    const direct = page.getByRole("button", { name, exact: true });
    if (await direct.count()) {
      await press(direct);
      // Knapper med varianter åpner også en meny ved siden av; den lukkes, så den ikke ligger over figuren.
      const menu = page.getByRole("menu");
      if (await menu.count()) {
        await page.keyboard.press("Escape");
        await menu.waitFor({ state: "detached" });
      }
      return;
    }
    const all = page.getByRole("dialog", { name: "Alle verktøy", exact: true });
    if (!(await all.count())) {
      const opener = page.getByRole("button", { name: "Alle verktøy", exact: true });
      await press((await opener.count()) ? opener : page.getByRole("button", { name: "Verktøy", exact: true }));
    }
    return press(all.getByRole("button", { name, exact: true }).first());
  };
  /**
   * Velg `item` i Analyser-menyen til objektet `name`: på raden i Utforsk (3D), ellers i menyen til
   * CAS-raden som definerer det (`casAnalyse`).
   */
  const analyse = async (name, item) => {
    await idle();
    if (!(await explore())) {
      const at = await until(async () => {
        const index = (await casRows()).findIndex((r) => r.defines === name);
        return index >= 0 ? index + 1 : undefined;
      }, `CAS-raden som definerer ${name}`);
      return casAnalyse(at, item);
    }
    const row = page.getByRole("listitem", { name: new RegExp(`^Objekt ${name}\\b`) });
    await row.click({ position: { x: 5, y: 5 } });
    await press(row.locator("[data-analyze]"));
    await press(page.getByRole("menu", { name: /^Analyser/ }).getByRole("menuitem", { name: item, exact: true }));
  };
  /**
   * Vis et panel. «Utforsk», «Verktøy» og «CAS» gir CAS-loggen med verktøykolonnen (i 3D gir
   * «Utforsk» Utforsk-panelet), «Regneark» regnearket. «Steg for steg» og «Verditabell» åpnes i
   * stedet for loggen (tilbakepilen går tilbake); Verditabell er hele tabellen med valg av
   * funksjoner og «Punkter», og uten funksjon lages `f(x) = x` først. Står det alt framme, skjer
   * ingenting. Tabellen under én CAS-rad er `casView("Verditabell")`.
   */
  const show = async (name) => {
    await idle();
    if (name === "Regneark") return app(name);
    if (name === "Utforsk" && (await explore())) {
      const back = page.getByRole("button", { name: "Tilbake til Utforsk", exact: true });
      if (await back.count()) await press(back);
      return;
    }
    if (name === "Utforsk" || name === "Verktøy" || name === "CAS") return casView("CAS");
    if (name === "Steg for steg") return casView(name);
    if (name === "Verditabell") {
      await casOpen();
      const header = page.locator("#panel-cas .panelhode");
      if (await header.locator("h2", { hasText: /^Verditabell$/ }).count()) return;
      if (!(await objects()).some((o) => o.kind === "function" && o.name)) {
        await type("f(x) = x");
        await until(async () => (await objects()).some((o) => o.kind === "function" && o.name), "funksjonen");
      }
      await press(header.getByRole("button", { name, exact: true }));
      return header.locator("h2", { hasText: /^Verditabell$/ }).waitFor();
    }
    throw new Error(`show(«${name}») finnes ikke`);
  };
  /** Bytt språk i Innstillinger → Generelt (språkvelgeren i toppfeltet er borte), og bruk valget. */
  async function language(id) {
    await idle();
    await page.keyboard.press("Control+,");
    const box = page.getByRole("dialog");
    await box.waitFor();
    await box.locator("select").first().selectOption(id);
    await box.locator("button[type=submit]").click();
    await closed(box);
  }

  async function typeAll(...texts) {
    for (const text of texts) await type(text);
  }

  // CAS-flaten: loggen med rader og grafikken ved siden av. Rad n er 1-basert; inntastingen nederst
  // er rad `antall rader + 1`. Svarene leses fra motoren (`cas_rows`), ikke fra skjermen.

  /** Radene i CAS-loggen, slik motoren har dem. */
  const casRows = () => rpc("cas_rows");
  /** Inntastingsfeltet på rad `row` (også inntastingen nederst). */
  const casField = (row) => page.getByRole("combobox", { name: `CAS-inntasting for rad ${row}`, exact: true });
  /** Listepunktet for den lagrede raden `row`. */
  const casLine = (row) => page.locator(".cas-row").nth(row - 1);
  /** Svaret på rad `row` som tekst fra motoren, eller `undefined`. */
  const casAnswer = async (row) => (await casRows())[row - 1]?.output?.text;
  /** Feilen under rad `row` (eller under inntastingen nederst). */
  const casError = (row) => page.locator(`#cas-error-${row}`);
  /** Øyet («Vis i grafikk») på rad `row`. Det står bare på lagrede rader som kan vises. */
  const casEye = (row) => casLine(row).getByRole("button", { name: /^Vis i grafikk/ });

  /** Gå til CAS-flaten om den ikke står framme. */
  async function casOpen() {
    await idle();
    if (!(await page.locator(".cas-panel").count())) await app("CAS");
  }

  /** Skriv `text` på rad `row` og trykk `key`. Venter ikke på svaret. */
  async function casEnter(row, text, key = "Enter") {
    await idle();
    await casField(row).fill(text);
    // Forslagslisten kommer etter en kort pause, og tar da Enter; ventes den inn, er det avgjort.
    await idle();
    await casField(row).press(key);
  }

  /**
   * Skriv en ny rad i inntastingen nederst, og vent til motoren har lagret den. Gir radnummeret.
   * «Lagret» er ikke det samme som at et objekt finnes (slik `type` venter på): raden kan være en
   * feilrad, vente på tolkning (Definisjon/Likning) eller ikke vises. Vent på objektet selv ved behov.
   * Avvises inntastingen (feil under feltet), feiler hjelperen, med mindre `rejected: true`; da gis
   * radnummeret når feilen står.
   */
  async function casType(text, { rejected = false } = {}) {
    await casOpen();
    const row = (await casRows()).length + 1;
    await casEnter(row, text);
    const outcome = await until(async () => {
      if (await casError(row).count()) return "rejected";
      return (await casRows()).length >= row ? "saved" : undefined;
    }, `CAS-rad ${row} «${text}»`);
    if (outcome === "rejected" && !rejected) {
      throw new Error(`CAS-rad ${row} «${text}» ble avvist: ${await casError(row).innerText()}`);
    }
    return row;
  }

  async function casTypeAll(...texts) {
    for (const text of texts) await casType(text);
  }

  /**
   * Vis rad `row` i grafikken (`shown = false` skjuler) med øyet, og vent til motoren har gjort det
   * eller feilen står under raden (f.eks. knappen som lager glidere).
   */
  async function casShow(row, shown = true) {
    await idle();
    const eye = casEye(row);
    if ((await eye.getAttribute("aria-pressed")) !== String(shown)) await press(eye);
    await until(
      async () => (await casRows())[row - 1]?.shown === shown || (await casError(row).count()) > 0,
      `at rad ${row} ${shown ? "vises" : "skjules"}`,
    );
  }

  /**
   * Skriv en rad med navn som ikke er definert, og lag gliderne med knappen i feilen (fra
   * inntastingen eller fra øyet). Gir teksten på knappen, eller `undefined` om raden ble vist uten.
   */
  async function casTypeWithSliders(text) {
    const row = await casType(text, { rejected: true });
    const button = casError(row).getByRole("button", { name: /^Lag glider/ });
    if (!(await button.count()) && (await casRows()).length >= row) {
      if ((await casEye(row).count()) && !(await casRows())[row - 1].shown) await casShow(row);
    }
    if (!(await button.count())) return undefined;
    const label = await button.textContent();
    await press(button);
    await until(async () => (await casRows())[row - 1]?.shown, `glidere for rad ${row}`);
    return label;
  }

  /**
   * Velg verktøyet `name` i CAS-flaten og klikk punktene (koordinater i grafikken). Venter til
   * verktøyet har laget en ny rad, og gir nummeret på den siste nye raden.
   */
  async function casConstruct(name, ...points) {
    await casOpen();
    const before = (await casRows()).length;
    await tool(name);
    for (const [x, y] of points) await click(x, y);
    return until(async () => {
      const now = (await casRows()).length;
      return now > before ? now : undefined;
    }, `en rad fra verktøyet ${name}`);
  }

  /**
   * Åpne menyen til rad `row` («Flere» under raden) og gi den. Raden må være lagret og regnet ut;
   * knappen står bare under raden som er valgt, så feltet får fokus først.
   */
  async function casMenu(row) {
    await idle();
    await casField(row).focus();
    const steps = page.getByRole("group", { name: `Neste steg for rad ${row}`, exact: true });
    await press(steps.getByRole("button", { name: "Flere", exact: true }));
    const menu = page.getByRole("menu", { name: "Flere", exact: true });
    await menu.waitFor();
    return menu;
  }

  /** Velg `item` i menyen til rad `row`. */
  async function casMenuItem(row, item) {
    const menu = await casMenu(row);
    await press(menu.getByRole("menuitem", { name: item, exact: true }));
  }

  // CAS-versjonene av hjelperne for Utforsk (`show`, `properties`, `analyse`, `rowFor`), så testene
  // kan flyttes til CAS-flaten når Utforsk fjernes. Raden eier objektet: alt åpnes fra raden.

  /**
   * Nummeret på den lagrede raden med inntastingen `text`, når den finnes. Venter på den.
   */
  const casRowNumber = (text) =>
    until(async () => {
      const index = (await casRows()).findIndex((r) => r.input === text);
      return index >= 0 ? index + 1 : undefined;
    }, `CAS-raden «${text}»`);

  /** Listepunktet for CAS-raden med inntastingen `text` (CAS-versjonen av `rowFor`). Venter på raden. */
  const casRowFor = async (text) => casLine(await casRowNumber(text));

  /**
   * Åpne egenskapene til objektet rad `row` eier (knappen ved siden av Slett), og gi visningen
   * (CAS-versjonen av `properties`). `row` kan også være inntastingen på raden.
   */
  async function casProperties(row) {
    await idle();
    const at = typeof row === "number" ? row : await casRowNumber(row);
    await press(casLine(at).getByRole("button", { name: `Egenskaper for rad ${at}`, exact: true }));
    const box = properties();
    await box.waitFor();
    await idle();
    return box;
  }

  /**
   * Velg `item` (f.eks. «Topp- og bunnpunkt», «Verditabell») i menyen til raden som eier
   * funksjonen (CAS-versjonen av `analyse`). `row` er radnummeret eller inntastingen på raden.
   */
  async function casAnalyse(row, item) {
    const at = typeof row === "number" ? row : await casRowNumber(row);
    await casMenuItem(at, item);
    await idle();
  }

  /**
   * CAS-versjonen av `show`: «CAS», «Utforsk» og «Verktøy» går til CAS-flaten (med
   * verktøykolonnen), «Regneark» til regnearket, «Steg for steg» åpner den i CAS-panelet, og
   * «Verditabell» åpner tabellen under første funksjonsrad (lager `f(x) = x` om det ikke finnes
   * en). Gir listepunktet for raden med tabellen ved «Verditabell». Tabellen viser bare den ene
   * funksjonen, uten valg av funksjoner og uten «Punkter».
   */
  async function casView(name) {
    await idle();
    if (name === "CAS" || name === "Utforsk" || name === "Verktøy") {
      await casOpen();
      // Står Steg for steg framme, gir tilbakepilen loggen igjen.
      const back = page.getByRole("button", { name: "Tilbake til CAS", exact: true });
      if (await back.count()) await press(back);
      return;
    }
    if (name === "Regneark") return app(name);
    if (name === "Steg for steg") {
      await casOpen();
      const header = page.locator("#panel-cas .panelhode");
      if (await header.locator("h2", { hasText: /^Steg for steg$/ }).count()) return;
      await press(header.getByRole("button", { name, exact: true }));
      return header.locator("h2", { hasText: /^Steg for steg$/ }).waitFor();
    }
    if (name === "Verditabell") {
      await casOpen();
      const fn = async () => {
        const all = await objects();
        const rows = await casRows();
        const index = rows.findIndex(
          (r) => r.shown && r.defines && all.some((o) => o.kind === "function" && o.name === r.defines),
        );
        return index >= 0 ? index + 1 : undefined;
      };
      let row = await fn();
      if (!row) {
        await casType("f(x) = x");
        row = await until(fn, "funksjonsraden");
      }
      if (!(await casLine(row).locator(".cas-row-table").count())) await casAnalyse(row, "Verditabell");
      await casLine(row).locator(".cas-row-table").waitFor();
      return casLine(row);
    }
    throw new Error(`casView(«${name}») finnes ikke`);
  }

  /** Tegnelisten motoren gir for `view` i utsnittet `VIEWPORT`. */
  const drawList = async (view = "graphics") =>
    (await rpc("draw_list", { view, viewport: VIEWPORT })).items;
  /** Det som tegnes for objektet (navn eller id), eventuelt bare elementer av én type. */
  async function drawn(object, kind) {
    const id = typeof object === "string" ? (await named(object)).id : object;
    return (await drawList()).filter((i) => i.object === id && (!kind || i.type === kind));
  }

  /** Raden i algebrafeltet for objektet med teksten `text`. */
  const rowFor = (text) => page.locator(`[data-row][aria-label="Objekt ${text}"]`);
  const dialog = (name) => page.getByRole("dialog", { name });
  /** Egenskapene til et objekt: visningen i Utforsk (eller dialogen når Utforsk ikke finnes). */
  const properties = (name = /^Egenskaper/) => page.getByRole("region", { name });
  /** Vent til dialogen er borte og det den satte i gang, er ferdig. */
  async function closed(box) {
    await box.waitFor({ state: "detached" });
    await idle();
  }

  /** Velg i Arkiv-menyen. */
  async function menu(item, { exact = true } = {}) {
    await idle();
    await page.getByRole("button", { name: /^(Arkiv|File):/ }).click();
    await page.getByRole("menuitem", { name: item, exact }).click();
    await idle();
  }

  /** Åpne Visning (om den ikke står åpen) og gi flaten. */
  async function view() {
    const box = page.getByRole("dialog", { name: /^(Visning|View)$/ });
    if (!(await box.count())) await press(page.getByRole("button", { name: /^(Visning|View)/ }));
    await box.waitFor();
    return box;
  }

  /** Velg fargetema i Visning: `Lyst`, `Mørkt` eller `Som systemet`. */
  async function chooseTheme(name) {
    const box = await view();
    await press(box.getByRole("button", { name, exact: true }));
    await idle();
  }

  /** Utfør `action`, som lagrer til filen `name` gjennom filvelgeren, og gi innholdet. */
  async function written(name, action) {
    // Utsnitt og paneler som er på vei til motoren, skal med i det som lagres.
    await idle();
    await rpc("test_set_dialog_path", { name });
    await action();
    const path = join(work, name);
    // Filen leses først når kommandoen er ferdig, så den ikke leses halvskrevet.
    await until(() => existsSync(path), `filen ${name}`);
    return readFileSync(path);
  }

  /** Etterlign brukerens medievalg (tema, kontrast, bevegelse). Gjelder til det endres. */
  async function emulateMedia(change) {
    media = { ...media, ...change };
    await page.emulateMedia(change);
    // «Som systemet» løses i appen (theme.ts) når nettleseren melder at fargevalget er endret; vent
    // til roten har fått det nye temaet, så neste lesing ikke ser det gamle.
    if (change.colorScheme && change.colorScheme !== "no-preference" && page.url().startsWith(url)) {
      await page
        .waitForFunction(
          (scheme) => {
            const chosen = localStorage.getItem("skolecas.theme");
            return (chosen && chosen !== "system") || document.documentElement.dataset.theme === scheme;
          },
          change.colorScheme,
          { timeout: 5000 },
        )
        .catch(() => undefined);
    }
  }

  /** Last siden på nytt og vent til oppstarten er ferdig. */
  async function reload() {
    await idle();
    await page.reload();
    await idle();
  }

  /**
   * Tom motor, tom arbeidsmappe og en ny side. Appen starter i CAS, og der står den til testen
   * velger noe annet; `start` velger en annen delapp med en gang.
   */
  async function reset({ start = null } = {}) {
    // Det forrige siden holder på med, skal ikke treffe den nye motoren. En side som aldri blir
    // ledig etter en feilet test, lukkes likevel.
    if (page.url().startsWith(url)) await idle(5000).catch(() => undefined);
    // Opptaket av den gamle konteksten kastes; `open` starter et nytt.
    tracing = false;
    await context.close();
    await rpc("test_reset");
    await rpc("test_set_dialog_path", { name: null });
    for (const name of readdirSync(work)) {
      if (name !== "data") rmSync(join(work, name), { recursive: true, force: true });
    }
    errors.length = 0;
    await open();
    await page.goto(url);
    await tabs().waitFor();
    await idle();
    if (start) {
      await app(start);
      // Fokus blir ikke stående på knappen som ble klikket.
      await page.evaluate(() => document.activeElement?.blur?.());
    }
  }

  return {
    /** Siden byttes ut av `reset`. */
    get page() {
      return page;
    },
    url,
    work,
    errors,
    rpc,
    objects,
    named,
    idle,
    until,
    press,
    show,
    properties,
    analyse,
    language,
    tabs,
    canvas,
    screen,
    click,
    drag,
    type,
    typeWithSliders,
    typeAll,
    field,
    inputError,
    casRows,
    casField,
    casLine,
    casAnswer,
    casError,
    casEye,
    casOpen,
    casEnter,
    casType,
    casTypeAll,
    casShow,
    casTypeWithSliders,
    casConstruct,
    casMenu,
    casMenuItem,
    casRowFor,
    casProperties,
    casAnalyse,
    casView,
    drawList,
    drawn,
    rowFor,
    dialog,
    closed,
    menu,
    view,
    chooseTheme,
    written,
    app,
    tool,
    emulateMedia,
    reload,
    reset,
    stop,
  };
}
