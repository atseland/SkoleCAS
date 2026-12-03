// Testoppsett: den ekte motoren bak en lokal testserver og en hodeløs Chrome. All inndata går til
// den hodeløse siden; ingenting sendes til skrivebordet.
//
// Nettleseren er den playwright-core forventer (`pnpm exec playwright-core install chromium`),
// eller den CHROME_PATH peker på.
//
// Ingen test venter et fast antall millisekunder. Det ventes på motoren (`until`), på det som
// vises (Playwrights lokatorer) og på at grensesnittet er ledig (`idle`).
//
// Miljøvariabler: E2E_CPU_THROTTLE bremser siden så mange ganger, E2E_SERVER_BIN peker på en
// ferdig bygget testserver (brukt av stress.mjs).
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const ui = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const root = resolve(ui, "..");

/** Utgangsutsnittet i grafikkvisningen: origo midt i, 60 piksler per enhet. */
const SCALE = 60;

/** Lengste ventetid. Romslig, så en travel maskin ikke feller en test. */
const TIMEOUT = 30_000;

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

export async function start() {
  const binary = process.env.E2E_SERVER_BIN || buildServer();
  const work = mkdtempSync(join(tmpdir(), "skolecas-e2e-"));
  // Port 0: hver server får sin egen ledige port, så flere arbeidstrær kan teste samtidig.
  const server = spawn(binary, ["--dist", join(ui, "dist"), "--work", work], {
    stdio: ["pipe", "pipe", "inherit"],
  });
  let browser;
  let context;
  let page;
  const errors = [];

  async function stop() {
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
      viewport: { width: 1280, height: 800 },
      locale: "nb-NO",
      colorScheme: "light",
    });
    page = await context.newPage();
    page.setDefaultTimeout(TIMEOUT);
    page.on("pageerror", (e) => errors.push(String(e)));
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
    const throttle = Number(process.env.E2E_CPU_THROTTLE || 1);
    if (throttle > 1) {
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
    browser = await chromium.launch({
      headless: true,
      executablePath: process.env.CHROME_PATH || undefined,
    });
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
    if (reply.error !== undefined) throw new Error(reply.error);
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
    const box = await canvas().boundingBox();
    return [box.x + box.width / 2 + x * SCALE, box.y + box.height / 2 - y * SCALE];
  }

  async function click(x, y) {
    const [sx, sy] = await screen(x, y);
    await page.mouse.move(sx, sy);
    await page.mouse.click(sx, sy);
    await idle();
  }

  async function drag(from, to) {
    const start = await screen(...from);
    const end = await screen(...to);
    await page.mouse.move(...start);
    await idle();
    await page.mouse.down();
    // Motoren spørres om hva som ligger under pekeren; bevegelser før svaret går tapt.
    await idle();
    await page.mouse.move(...end, { steps: 8 });
    await page.mouse.up();
    await idle();
  }

  /** Skriv i inntastingsfeltet og vent til objektet er der. */
  async function type(text) {
    await idle();
    const field = page.getByRole("textbox", { name: "Inntasting" });
    await field.fill(text);
    await field.press("Enter");
    await until(async () => (await field.inputValue()) === "", `at «${text}» ble godtatt`);
  }

  async function press(button) {
    await idle();
    await button.click();
    await idle();
  }
  const app = (name) =>
    press(page.getByRole("navigation", { name: "Velg app" }).getByRole("button", { name }));
  const tool = (name) => press(page.getByRole("button", { name, exact: true }));

  /** Last siden på nytt og vent til oppstarten er ferdig. */
  async function reload() {
    await idle();
    await page.reload();
    await idle();
  }

  /** Tom motor, tom arbeidsmappe og en ny side. */
  async function reset() {
    // Det forrige siden holder på med, skal ikke treffe den nye motoren. En side som aldri blir
    // ledig etter en feilet test, lukkes likevel.
    if (page.url().startsWith(url)) await idle(5000).catch(() => undefined);
    await context.close();
    await rpc("test_reset");
    await rpc("test_set_dialog_path", { name: null });
    for (const name of readdirSync(work)) {
      if (name !== "data") rmSync(join(work, name), { recursive: true, force: true });
    }
    errors.length = 0;
    await open();
    await page.goto(url);
    await page.getByRole("textbox", { name: "Inntasting" }).waitFor();
    await idle();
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
    canvas,
    screen,
    click,
    drag,
    type,
    app,
    tool,
    reload,
    reset,
    stop,
  };
}
