// Lager referansebilder av designflatene: docs/design/referanse/<Flate>.png.
// Kjør fra ui/ (der playwright-core er installert):
//   node ../docs/design/render/render.mjs            alle flater
//   node ../docs/design/render/render.mjs Main CAS   bare disse
// Skriftene hentes fra Google Fonts, så maskinen må ha nett.
import { createServer } from "node:http";
import { readFile, mkdir } from "node:fs/promises";
import { dirname, extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
const require = createRequire(resolve(process.cwd(), "package.json"));
const { chromium } = require("playwright-core");

const canvas = JSON.parse(await readFile(join(root, "flater/canvas.json"), "utf8"));
const wanted = process.argv.slice(2);
const boards = Object.entries(canvas.boards)
  .map(([file, b]) => ({ name: file.replace(/\.dc\.html$/, ""), w: b.w, h: b.h }))
  .filter((b) => !wanted.length || wanted.includes(b.name));

const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2", ".svg": "image/svg+xml", ".json": "application/json" };
const server = createServer(async (req, res) => {
  const path = join(root, decodeURIComponent(new URL(req.url, "http://x").pathname));
  if (!path.startsWith(root)) return res.writeHead(403).end();
  try {
    const body = await readFile(path);
    res.writeHead(200, { "content-type": types[extname(path)] ?? "application/octet-stream" }).end(body);
  } catch {
    res.writeHead(404).end();
  }
});
await new Promise((r) => server.listen(0, r));
const base = `http://127.0.0.1:${server.address().port}`;

const out = join(root, "referanse");
await mkdir(out, { recursive: true });
const browser = await chromium.launch({ headless: true, executablePath: process.env.CHROME_PATH });
try {
  for (const b of boards) {
    const page = await browser.newPage({ viewport: { width: b.w, height: b.h } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto(`${base}/render/page.html`);
    await page.evaluate((name) => window.renderDesign(name), b.name);
    await page.screenshot({ path: join(out, `${b.name}.png`) });
    console.log(`${b.name} ${b.w}x${b.h}${errors.length ? "  FEIL: " + errors.join(" | ") : ""}`);
    await page.close();
  }
} finally {
  await browser.close();
  server.close();
}
