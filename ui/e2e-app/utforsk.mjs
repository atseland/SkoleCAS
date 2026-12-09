// Midlertidig utforsking av spiken; slettes før commit.
import { startWdioSession, cleanupWdioSession } from "@wdio/tauri-service";
import net from "node:net";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const bin = path.resolve(here, "../../target/debug/skolecas-app");
const port = await new Promise((res) => {
  const s = net.createServer().listen(0, "127.0.0.1", () => {
    const p = s.address().port;
    s.close(() => res(p));
  });
});
console.log("port", port);
const t0 = Date.now();
const browser = await startWdioSession({
  browserName: "tauri",
  "tauri:options": { application: bin },
  "wdio:tauriServiceOptions": {
    appBinaryPath: bin,
    driverProvider: "embedded",
    embeddedPort: port,
    env: { SKOLECAS_E2E_TEMP_DATA: "1" },
    startTimeout: 60000,
  },
});
console.log("session etter", Date.now() - t0, "ms");
try {
  console.log("url", await browser.getUrl());
  console.log("title", await browser.getTitle());
  const text = await browser.execute(() => document.body.innerText.slice(0, 600));
  console.log("body", JSON.stringify(text));
  const tabs = await browser.execute(() =>
    [...document.querySelectorAll('[role="tab"]')].map((t) => t.textContent),
  );
  console.log("tabs", tabs);
  await browser.saveScreenshot(path.resolve(here, "skjermbilder/utforsk.png"));
} finally {
  await cleanupWdioSession(browser);
}
