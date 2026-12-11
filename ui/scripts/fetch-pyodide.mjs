// Gjør Pyodide og Python-pakkene appen har med seg klare, så appen virker uten nett.
//
// Kjernen kommer fra npm-pakken `pyodide`. Pakkene (numpy, matplotlib, scipy og det de trenger)
// lastes ned én gang fra Pyodides CDN og kontrolleres mot sjekksummen i pyodide-lock.json.
// Det ferdige settet (ca. 40 MB) settes sammen i et mellomlager utenfor arbeidstreet, som alle
// arbeidstrær deler, og `ui/public/pyodide` er en symlenke dit. `vite build` kopierer innholdet
// (ikke lenka) inn i `dist/pyodide`, så Tauri-bygget får filene med, og `vite dev` leser dem
// gjennom lenka.
//
// Mellomlageret: `$SKOLECAS_PYODIDE_CACHE` hvis satt, ellers `$XDG_CACHE_HOME/skolecas/pyodide`,
// ellers `~/Library/Caches/skolecas/pyodide` (macOS) eller `~/.cache/skolecas/pyodide`. Én
// undermappe per Pyodide-versjon.
//
// Låsefila skrives på nytt med bare pakkene som er med, så appen aldri prøver å hente noe den ikke
// har.
//
// Hele settet forhåndskompileres til .pyc med `pyodide py-compile` (pyodide-build, kjørt med uv og
// Python 3.14 som Pyodide). Python slipper da å kompilere kilden ved hver import: målt i Node er
// kjernen ca. 4 ganger raskere å starte (stdlib) og numpy, matplotlib og scipy 4 til 5 ganger
// raskere å importere, til ca. 7 MB mer på disk (se docs/python-kjoring.md). py-compile gir
// ren-Python-hjulene nye navn og skriver låsefila på nytt. Uten uv brukes settet ukompilert, med
// en advarsel.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  copyFileSync,
  cpSync,
  existsSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  readlinkSync,
  renameSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { homedir, platform } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** Pakkene elevene kan importere. Avhengighetene tas med automatisk. */
export const PACKAGES = ["numpy", "matplotlib", "scipy"];

const ui = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const core = join(ui, "node_modules", "pyodide");
const link = join(ui, "public", "pyodide");

const CORE_FILES = ["pyodide.mjs", "pyodide.asm.mjs", "pyodide.asm.wasm", "python_stdlib.zip"];

const lock = JSON.parse(readFileSync(join(core, "pyodide-lock.json"), "utf8"));
const version = JSON.parse(readFileSync(join(core, "package.json"), "utf8")).version;
const cdn = `https://cdn.jsdelivr.net/pyodide/v${version}/full/`;

function cacheRoot() {
  if (process.env.SKOLECAS_PYODIDE_CACHE) return resolve(process.env.SKOLECAS_PYODIDE_CACHE);
  if (process.env.XDG_CACHE_HOME) return join(process.env.XDG_CACHE_HOME, "skolecas", "pyodide");
  const base =
    platform() === "darwin" ? join(homedir(), "Library", "Caches") : join(homedir(), ".cache");
  return join(base, "skolecas", "pyodide");
}

function withDependencies(names) {
  const found = new Set();
  const visit = (name) => {
    if (found.has(name)) return;
    const entry = lock.packages[name];
    if (!entry) throw new Error(`pakken ${name} finnes ikke i Pyodide ${version}`);
    found.add(name);
    entry.depends.forEach(visit);
  };
  names.forEach(visit);
  return [...found].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
}

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const mb = (n) => `${(n / 1e6).toFixed(1)} MB`;

const names = withDependencies(PACKAGES);
const root = join(cacheRoot(), version);
const wheels = join(root, "wheels");
const site = join(root, "site");
/** pyodide-build for py-compile; fastsatt så settet blir det samme hver gang. */
const BUILD_TOOL = "pyodide-build==0.39.4";
const stamp = JSON.stringify({ version, names, pyc: BUILD_TOOL });
const stampFile = join(site, ".complete");

async function wheel(entry) {
  const cached = join(wheels, entry.file_name);
  if (existsSync(cached) && sha256(readFileSync(cached)) === entry.sha256) return cached;
  const response = await fetch(cdn + entry.file_name);
  if (!response.ok) throw new Error(`${entry.file_name}: HTTP ${response.status}`);
  const bytes = Buffer.from(await response.arrayBuffer());
  if (sha256(bytes) !== entry.sha256) throw new Error(`${entry.file_name}: feil sjekksum`);
  // Skrives under et midlertidig navn, så et annet arbeidstre aldri leser en halv fil.
  const part = `${cached}.${process.pid}`;
  writeFileSync(part, bytes);
  renameSync(part, cached);
  return cached;
}

/**
 * Kompiler .py til .pyc i hjulene og stdlib-fila. py-compile skriver om hjulene ett for ett og
 * låsefila til slutt, så den kjøres på en kopi: krasjer den halvveis, ville sjekksummene i
 * låsefila ikke passe med hjulene, og Pyodide nekter å laste dem («Failed to fetch», sett på
 * Windows med contourpy). Feiler det, brukes settet ukompilert.
 */
function precompile(dir) {
  const copy = `${dir}.pyc`;
  rmSync(copy, { recursive: true, force: true });
  cpSync(dir, copy, { recursive: true });
  try {
    execFileSync(
      "uvx",
      ["--python", "3.14", "--from", BUILD_TOOL, "pyodide", "py-compile", "--silent", copy],
      {
        stdio: ["ignore", "pipe", "pipe"],
      },
    );
  } catch (error) {
    rmSync(copy, { recursive: true, force: true });
    const output = `${error.stdout ?? ""}\n${error.stderr ?? ""}`;
    const stderr = output.trim().split("\n").slice(-8).join("\n");
    console.warn(
      `Advarsel: py-compile feilet, pakkene brukes ukompilert (${String(error.message).split("\n")[0]})`,
    );
    if (stderr) console.warn(stderr);
    return;
  }
  rmSync(dir, { recursive: true, force: true });
  renameSync(copy, dir);
}

async function assemble() {
  mkdirSync(wheels, { recursive: true });
  const tmp = `${site}.tmp-${process.pid}`;
  rmSync(tmp, { recursive: true, force: true });
  mkdirSync(tmp, { recursive: true });
  for (const file of CORE_FILES) copyFileSync(join(core, file), join(tmp, file));
  let bytes = 0;
  for (const name of names) {
    const entry = lock.packages[name];
    const source = await wheel(entry);
    copyFileSync(source, join(tmp, entry.file_name));
    bytes += readFileSync(source).length;
  }
  const packages = Object.fromEntries(names.map((name) => [name, lock.packages[name]]));
  writeFileSync(join(tmp, "pyodide-lock.json"), JSON.stringify({ ...lock, packages }));
  writeFileSync(join(tmp, ".complete"), stamp);
  precompile(tmp);
  const coreBytes = CORE_FILES.reduce((sum, f) => sum + readFileSync(join(tmp, f)).length, 0);
  // Byttes inn i ett steg; mister et annet arbeidstre kappløpet, brukes det som kom først.
  rmSync(site, { recursive: true, force: true });
  try {
    renameSync(tmp, site);
  } catch {
    rmSync(tmp, { recursive: true, force: true });
  }
  console.log(
    `Pyodide ${version}: kjerne ${mb(coreBytes)}, ${names.length} pakker ${mb(bytes)} (${names.join(", ")}) i ${site}`,
  );
}

if (!(existsSync(stampFile) && readFileSync(stampFile, "utf8") === stamp)) await assemble();

// ui/public/pyodide skal peke på det ferdige settet.
let current;
try {
  current = lstatSync(link).isSymbolicLink() ? readlinkSync(link) : null;
} catch {
  current = undefined;
}
if (current !== site) {
  rmSync(link, { recursive: true, force: true });
  mkdirSync(dirname(link), { recursive: true });
  symlinkSync(site, link, "dir");
}
