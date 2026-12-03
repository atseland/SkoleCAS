// Testoppsett: den ekte motoren bak en lokal testserver og en hodeløs Chrome. All inndata går til
// den hodeløse siden; ingenting sendes til skrivebordet.
//
// Nettleseren er den playwright-core forventer (`pnpm exec playwright-core install chromium`),
// eller den CHROME_PATH peker på.
import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const ui = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const root = resolve(ui, "..");

/** Utgangsutsnittet i grafikkvisningen: origo midt i, 60 piksler per enhet. */
const SCALE = 60;

function buildServer() {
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

// --- 3d --- WebGL i programvare, så 3D-testene ikke avhenger av en grafikkprosessor.
export const GL = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];

export async function start({ args = [] } = {}) {
  const binary = buildServer();
  const work = mkdtempSync(join(tmpdir(), "skolecas-e2e-"));
  const server = spawn(binary, ["--dist", join(ui, "dist"), "--work", work], {
    stdio: ["pipe", "pipe", "inherit"],
  });
  const url = await new Promise((done, failed) => {
    server.once("error", failed);
    server.once("exit", (code) => failed(new Error(`testserveren avsluttet (${code})`)));
    createInterface({ input: server.stdout }).on("line", (line) => {
      if (line.startsWith("listening ")) done(line.slice("listening ".length));
    });
  });
  const browser = await chromium.launch({
    headless: true,
    executablePath: process.env.CHROME_PATH || undefined,
    args,
  });
  const context = await browser.newContext({
    viewport: { width: 1280, height: 800 },
    locale: "nb-NO",
    colorScheme: "light",
  });
  const page = await context.newPage();
  page.setDefaultTimeout(10_000);
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));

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

  /** Vent til `probe` gir noe sant. */
  async function until(probe, what) {
    const deadline = Date.now() + 10_000;
    for (;;) {
      const result = await probe();
      if (result) return result;
      if (Date.now() > deadline) throw new Error(`ventet forgjeves på ${what}`);
      await new Promise((done) => setTimeout(done, 30));
    }
  }

  const canvas = () => page.locator(".graphics canvas").first();

  /** Skjermpunktet til et punkt i koordinatsystemet, med utgangsutsnittet. */
  async function screen(x, y) {
    const box = await canvas().boundingBox();
    return [box.x + box.width / 2 + x * SCALE, box.y + box.height / 2 - y * SCALE];
  }

  async function click(x, y) {
    const [sx, sy] = await screen(x, y);
    await page.mouse.move(sx, sy);
    await page.mouse.click(sx, sy);
  }

  async function drag(from, to) {
    await page.mouse.move(...(await screen(...from)));
    await page.mouse.down();
    await page.mouse.move(...(await screen(...to)), { steps: 8 });
    await page.mouse.up();
  }

  /** Skriv i inntastingsfeltet og vent til objektet er der. */
  async function type(text) {
    const field = page.getByRole("combobox", { name: "Inntasting" });
    await field.fill(text);
    await field.press("Enter");
    await until(async () => (await field.inputValue()) === "", `at «${text}» ble godtatt`);
  }

  const app = (name) =>
    page.getByRole("navigation", { name: "Velg app" }).getByRole("button", { name }).click();
  const tool = (name) => page.getByRole("button", { name, exact: true }).click();

  /** Tom motor og en nylastet side. */
  async function reset() {
    await rpc("test_reset");
    await rpc("test_set_dialog_path", { name: null });
    await page.goto(url);
    await page.evaluate(() => localStorage.clear());
    await page.reload();
    await page.getByRole("combobox", { name: "Inntasting" }).waitFor();
    errors.length = 0;
  }

  async function stop() {
    await browser.close();
    server.stdin.end();
    rmSync(work, { recursive: true, force: true });
  }

  return {
    page,
    url,
    work,
    errors,
    rpc,
    objects,
    named,
    until,
    canvas,
    screen,
    click,
    drag,
    type,
    app,
    tool,
    reset,
    stop,
  };
}
