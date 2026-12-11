// Starter den ekte Tauri-appen (WKWebView på macOS, WebView2 på Windows) og gir en WebDriver-økt mot den.
// Bygges av `pnpm e2e:app` (se package.json): debug-binær med UI innebygd og featuren
// `e2e-webdriver`, som legger en WebDriver-server i selve appen. Serveren starter bare når
// tjenesten setter `TAURI_WEBDRIVER_PORT`, og bare på 127.0.0.1.
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import net from "node:net";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

// Rolig logg fra webdriverio; må settes før pakken lastes.
process.env.WDIO_LOG_LEVEL ??= "warn";
const { cleanupWdioSession, startWdioSession } = await import("@wdio/tauri-service");

const here = path.dirname(fileURLToPath(import.meta.url));
const WINDOWS = process.platform === "win32";
export const BINARY =
  process.env.E2E_APP_BIN ||
  path.resolve(here, `../../target/debug/skolecas-app-e2e${WINDOWS ? ".exe" : ""}`);
/** Tasten som markerer alt i et felt sammen med «a». */
export const MOD = process.platform === "darwin" ? "Meta" : "Control";
export const SHOTS = path.resolve(here, "skjermbilder");

/** En ledig port på 127.0.0.1, ny for hver kjøring, så to kjøringer i køen ikke deler port. */
function freePort() {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
}

/**
 * Er prosessen som lytter på `port` appen vi startet? Pluginen logger bare en feil og kjører videre
 * uten server når porten er tatt, og da kunne testen styrt en annen kjørings app. Appen vår har den
 * unike datamappa i miljøet sitt; `ps eww` viser miljøet til egne prosesser.
 */
function listenerPid(port, marker) {
  if (WINDOWS) return windowsListenerPid(port);
  const pids = execFileSync("lsof", ["-nP", `-iTCP:${port}`, "-sTCP:LISTEN", "-t"], {
    encoding: "utf8",
  })
    .split("\n")
    .filter(Boolean);
  const ours =
    pids.length === 1 &&
    execFileSync("ps", ["eww", "-p", pids[0]], { encoding: "utf8" }).includes(marker);
  return ours ? Number(pids[0]) : null;
}

/**
 * Windows: miljøet til en annen prosess kan ikke leses, så sjekken er svakere enn på macOS: én
 * prosess lytter på porten, og den kjører binæren testen startet (bildenavnet). To samtidige
 * kjøringer av samme binær skilles ikke; i VM-en kjøres én om gangen.
 */
function windowsListenerPid(port) {
  // Lyttende TCP-porter har fremmed adresse 0.0.0.0:0; tilstandsordet (LISTENING) er oversatt.
  const pids = new Set(
    execFileSync("netstat", ["-ano", "-p", "TCP"], { encoding: "utf8" })
      .split("\n")
      .map((line) => line.trim().split(/\s+/))
      .filter((cols) => cols[1] === `127.0.0.1:${port}` && cols[2] === "0.0.0.0:0")
      .map((cols) => cols.at(-1)),
  );
  if (pids.size !== 1) return null;
  const [pid] = pids;
  const image = execFileSync("tasklist", ["/FI", `PID eq ${pid}`, "/FO", "CSV", "/NH"], {
    encoding: "utf8",
  });
  return image.toLowerCase().startsWith(`"${path.basename(BINARY).toLowerCase()}"`)
    ? Number(pid)
    : null;
}

/** Sletter datamappa; på Windows kan filer i den være låst et øyeblikk etter at appen er stoppet. */
function removeDir(dir) {
  rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}

/**
 * Dreper appen og sletter datamappa når node avsluttes (også med SIGTERM/SIGINT fra køen eller et
 * tidsavbrudd), ellers lever appen videre og holder en plass i testkjor-køen. SIGKILL kan ikke fanges.
 * Settes opp idet mappa lages, før appen startes, så et signal under oppstarten også rydder. Appen
 * finnes på datamappa i miljøet sitt (`ps -E`), så pid-en trengs ikke på forhånd. På Windows finnes
 * ikke `ps -E`; der drepes pid-en `startApp` fant (med barneprosessene til WebView2), via funksjonen
 * som returneres.
 */
function guardLifetime(dir) {
  const known = new Set();
  const release = () => {
    try {
      if (WINDOWS) {
        for (const pid of known)
          execFileSync("taskkill", ["/PID", String(pid), "/T", "/F"], { stdio: "ignore" });
      } else {
        for (const line of execFileSync("ps", ["-A", "-ww", "-E", "-o", "pid=,command="], {
          encoding: "utf8",
        }).split("\n")) {
          const pid = Number(line.trim().split(/\s+/)[0]);
          if (pid && pid !== process.pid && line.includes(dir)) process.kill(pid, "SIGKILL");
        }
      }
    } catch {
      // ps/taskkill feilet, eller prosessen er borte eller kan ikke drepes.
    }
    removeDir(dir);
  };
  process.once("exit", release);
  for (const signal of ["SIGTERM", "SIGINT", "SIGHUP"]) {
    process.once(signal, () => {
      release();
      process.exit(128);
    });
  }
  // `forget` etter stopp: Windows gjenbruker pid-er, og vakta skal ikke drepe en annen prosess senere.
  return { remember: (pid) => known.add(pid), forget: () => known.clear() };
}

/** Start appen med en midlertidig datamappe, og gi `{ browser, port, stop }`. */
export async function startApp({ startTimeout = 60_000 } = {}) {
  const port = await freePort();
  // Appen lager datamappa i denne mappa (selftest::data_dir) og får aldri røre brukerens ekte data.
  // Mappa slettes i `stop`, også når appen avsluttes med signal og ikke rydder selv.
  const dir = mkdtempSync(path.join(tmpdir(), "skolecas-app-e2e-"));
  const guard = guardLifetime(dir);
  let browser;
  try {
    browser = await startWdioSession({
      browserName: "tauri",
      "tauri:options": { application: BINARY },
      "wdio:tauriServiceOptions": {
        appBinaryPath: BINARY,
        driverProvider: "embedded",
        embeddedPort: port,
        startTimeout,
        env: {
          SKOLECAS_E2E_TEMP_DATA: dir,
          // Uten fokus fra skrivebordet (E2E_APP_FOCUS=1 gir vanlig vindu).
          SKOLECAS_E2E_BACKGROUND: process.env.E2E_APP_FOCUS === "1" ? "0" : "1",
        },
      },
    });
    const pid = listenerPid(port, dir);
    if (!pid) throw new Error(`porten ${port} er ikke bundet av appen testen startet`);
    guard.remember(pid);
  } catch (error) {
    if (browser) await cleanupWdioSession(browser).catch(() => {});
    removeDir(dir);
    throw error;
  }
  return {
    browser,
    port,
    dir,
    async stop() {
      try {
        await cleanupWdioSession(browser);
        guard.forget();
      } finally {
        removeDir(dir);
      }
    },
  };
}

/**
 * Feiler tydelig når webviewen er skjult (låst eller sovende skjerm): da kjører ikke
 * requestAnimationFrame, WebGL tegner ikke, og et tomt 3D-lerret ville ellers sett ut som en appfeil.
 */
export async function assertWebviewVisible(browser) {
  const state = await browser.execute(() => document.visibilityState);
  if (state !== "visible") {
    throw new Error(
      `webviewen er ${state}: skjermen er låst eller sover, så WebGL tegner ikke. Lås opp Macen og kjør på nytt.`,
    );
  }
}
