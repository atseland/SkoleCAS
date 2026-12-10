import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
const here = dirname(fileURLToPath(import.meta.url));
const which = process.argv[2]; const probes = process.argv.slice(3);
const dir = resolve(here, which);
const req = createRequire(dir + "/");
const { createServer } = await import(req.resolve("vite"));
const { chromium } = req("playwright-core");
const port = which === "s1" ? 5171 : 5172;
const server = await createServer({ root: dir, configFile: dir + "/vite.config.js", logLevel: "warn" });
await server.listen();
const browser = await chromium.launch({ headless: true });
for (const p of probes) {
  const page = await browser.newPage();
  const lines = [];
  page.on("console", (m) => lines.push(`[${m.type()}] ${m.text()}`));
  page.on("pageerror", (e) => lines.push(`[pageerror] ${e.message}`));
  await page.goto(`http://127.0.0.1:${port}/?p=${p}`);
  try { await page.waitForFunction(() => window.__done, null, { timeout: 8000 }); } catch { lines.push("[runner] TIMEOUT waiting __done"); }
  await page.waitForTimeout(150);
  console.log(`===== ${which} ${p}`);
  console.log(lines.filter((l) => !l.includes("[vite]")).join("\n"));
  await page.close();
}
await browser.close(); await server.close();
