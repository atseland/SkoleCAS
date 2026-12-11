// Python-workeren: laster Pyodide, kjører elevens kode og strømmer utskrift tilbake.
//
// input() og avbrudd går gjennom delt minne (SharedArrayBuffer), fordi Python kjører synkront og
// ikke kan vente på meldinger. Uten delt minne (siden er ikke cross-origin-isolert) virker ikke
// input(), og Stopp må starte workeren på nytt.
import type { PyodideAPI } from "pyodide";
import {
  DATA_BYTES,
  type FigureData,
  type FigureLayout,
  type FigureDescription,
  type FromWorker,
  type SharedBuffers,
  Slot,
  type ToWorker,
  type UserFile,
  type WrittenFile,
} from "./protocol";
import { lockDown } from "./sandbox";
import skolepyMpl from "./skolepy_mpl.py?raw";
import skolepyTurtle from "./skolepy_turtle.py?raw";
import skolepy from "./skolepy.py?raw";

declare const self: {
  postMessage(message: FromWorker, transfer: Transferable[]): void;
  onmessage: ((event: MessageEvent<ToWorker>) => void) | null;
  skolepyReadLine: () => string | null;
  skolepyFigure: (
    png: Uint8Array,
    width: number,
    height: number,
    description: string,
    data: string,
    layout: string,
    line: number,
    file: string,
  ) => void;
  skolepyTurtle: (ops: string) => void;
};

let pyodide: PyodideAPI;
let runPy: (code: string, modules: string[]) => string;
/** Samme mappe som WORKDIR i skolepy.py. */
const WORKDIR = "/home/pyodide/skolepy";
/** Tekstfiler programmet skriver, vises i editoren opp til denne størrelsen. */
const MAX_TEXT_BYTES = 1_000_000;
/** Større filer enn dette sendes ikke tilbake. */
const MAX_FILE_BYTES = 20_000_000;
let shared: SharedBuffers | null = null;
let current = 0;
/** Navnet på hver modul eleven kan importere → pakken i låsefila. */
const packageOf = new Map<string, string>();
/** Pakker som lastes akkurat nå, så en kjøring kan vente på dem i stedet for å laste dem to ganger. */
const inflight = new Map<string, Promise<void>>();
/** Kjøringer eleven har stoppet mens de ventet på pakker. */
const cancelled = new Set<number>();
/** Pakkene som lastes i bakgrunnen når kjernen er klar, én om gangen. */
const PRELOAD = ["numpy", "matplotlib", "scipy"];

const post = (message: FromWorker, transfer: Transferable[] = []) =>
  self.postMessage(message, transfer);

function writer(stream: "stdout" | "stderr") {
  const decoder = new TextDecoder();
  return {
    isatty: false,
    write(buffer: Uint8Array) {
      const text = decoder.decode(buffer, { stream: true });
      if (text) post({ type: "output", id: current, stream, text });
      return buffer.length;
    },
  };
}

/** Vent på en linje fra eleven. `null` betyr at kjøringen ble stoppet. */
function readLine(): string | null {
  if (!shared) throw new Error(INPUT_UNAVAILABLE);
  const control = new Int32Array(shared.control);
  Atomics.store(control, 0, Slot.Waiting);
  post({ type: "input", id: current });
  while (Atomics.load(control, 0) === Slot.Waiting) Atomics.wait(control, 0, Slot.Waiting);
  const state = Atomics.load(control, 0);
  Atomics.store(control, 0, Slot.Idle);
  if (state === Slot.Cancelled) return null;
  const length = Math.min(Atomics.load(control, 1), DATA_BYTES);
  // TextDecoder godtar ikke delt minne direkte, så bytene kopieres først.
  return new TextDecoder().decode(new Uint8Array(shared.data, 0, length).slice());
}

/** Engelsk som Pythons egne meldinger; grensesnittet forklarer den på elevens språk. */
const INPUT_UNAVAILABLE = "input() is not available: this window cannot share memory with Python";

const debug = (text: string) => post({ type: "debug", text });

async function init(baseUrl: string, buffers: SharedBuffers | null) {
  shared = buffers;
  const { loadPyodide } = (await import(/* @vite-ignore */ `${baseUrl}pyodide.mjs`)) as {
    loadPyodide: (options: object) => Promise<PyodideAPI>;
  };
  pyodide = await loadPyodide({ indexURL: baseUrl, lockFileURL: `${baseUrl}pyodide-lock.json` });
  pyodide.setStdout(writer("stdout"));
  pyodide.setStderr(writer("stderr"));
  pyodide.setStdin({ stdin: () => readLine() ?? null });
  if (shared) pyodide.setInterruptBuffer(new Int32Array(shared.interrupt));

  const lock = (await (await fetch(`${baseUrl}pyodide-lock.json`)).json()) as {
    packages: Record<string, { imports: string[] }>;
  };
  for (const [name, entry] of Object.entries(lock.packages))
    for (const module of entry.imports) packageOf.set(module, name);

  self.skolepyReadLine = readLine;
  self.skolepyFigure = (png, width, height, description, data, layout, line, file) => {
    const bytes = png.slice();
    let parsed: FigureDescription | null = null;
    let figureData: FigureData | null = null;
    try {
      parsed = JSON.parse(description) as FigureDescription | null;
    } catch {
      // Uten beskrivelse får figuren en enkel alt-tekst.
    }
    try {
      figureData = JSON.parse(data) as FigureData | null;
    } catch {
      // Uten dataene får figuren ikke «Send til grafikk».
    }
    let figureLayout: FigureLayout | null = null;
    try {
      figureLayout = JSON.parse(layout) as FigureLayout | null;
    } catch {
      // Uten oppsettet vises figuren som originalen i Lettlest.
    }
    post(
      {
        type: "figure",
        id: current,
        png: bytes,
        width,
        height,
        description: parsed,
        data: figureData,
        layout: figureLayout,
        line,
        file,
      },
      [bytes.buffer],
    );
  };
  self.skolepyTurtle = (ops) => post({ type: "turtle", id: current, ops });
  pyodide.FS.mkdirTree("/skolepy");
  pyodide.FS.writeFile("/skolepy/_skolepy.py", skolepy);
  pyodide.FS.writeFile("/skolepy/_skolepy_mpl.py", skolepyMpl);
  // Vår turtle ligger først i sys.path og erstatter standardmodulen, som trenger tkinter.
  pyodide.FS.writeFile("/skolepy/turtle.py", skolepyTurtle);
  pyodide.runPython("import sys; sys.path.insert(0, '/skolepy'); import _skolepy");
  runPy = pyodide.pyimport("_skolepy").run;
  // Etter dette er alt lastet; fra nå av kan elevkode kjøre.
  lockDown();
  post({ type: "ready", python: pyodide.runPython("import sys; sys.version.split()[0]") });
  void preload();
}

const isLoaded = (name: string) => name in pyodide.loadedPackages;

/** Last én pakke (med det den trenger). Er den allerede på vei, venter kallet på den samme lastingen. */
function ensure(name: string): Promise<void> {
  if (isLoaded(name)) return Promise.resolve();
  let promise = inflight.get(name);
  if (!promise) {
    promise = pyodide
      .loadPackage(name, { messageCallback: debug, errorCallback: debug })
      .then(() => undefined)
      .finally(() => {
        inflight.delete(name);
        post({ type: "packages", loaded: Object.keys(pyodide.loadedPackages) });
      });
    inflight.set(name, promise);
  }
  return promise;
}

/** Last pakkene i bakgrunnen, én om gangen. En feil her tas igjen når koden trenger pakken. */
async function preload() {
  for (const name of PRELOAD) {
    try {
      await ensure(name);
    } catch (error) {
      debug(`bakgrunnslasting av ${name} feilet: ${String(error)}`);
    }
  }
}

/** Last pakkene koden importerer, hvis de er med i appen. Ukjente moduler feiler i Python. */
async function loadImports(id: number, sources: string[]) {
  const modules: string[] = [];
  for (const code of sources) {
    try {
      modules.push(...pyodide.pyimport("pyodide.code").find_imports(code).toJs());
    } catch {
      // Syntaksfeil: kompileringen i run() melder fra.
    }
  }
  const wanted = [...new Set(modules.map((m) => packageOf.get(m.split(".")[0])))].filter(
    (p): p is string => p !== undefined && !isLoaded(p),
  );
  if (wanted.length === 0) return;
  // Grensesnittet viser «Laster …» så lenge kjøringen venter.
  post({ type: "loading", id, packages: wanted });
  try {
    for (const name of wanted) await ensure(name);
  } finally {
    post({ type: "loading", id, packages: [] });
  }
}

const isDir = (path: string) => pyodide.FS.isDir(pyodide.FS.stat(path).mode);

function removeTree(path: string) {
  for (const name of pyodide.FS.readdir(path)) {
    if (name === "." || name === "..") continue;
    const child = `${path}/${name}`;
    if (isDir(child)) {
      removeTree(child);
      pyodide.FS.rmdir(child);
    } else pyodide.FS.unlink(child);
  }
}

/** Tøm arbeidsmappen og skriv elevens filer dit. Gir innholdet, så endringer kan finnes etterpå. */
function prepare(files: UserFile[]) {
  pyodide.FS.mkdirTree(WORKDIR);
  removeTree(WORKDIR);
  const written = new Map<string, Uint8Array>();
  const encoder = new TextEncoder();
  for (const file of files) {
    const bytes = encoder.encode(file.text);
    pyodide.FS.writeFile(`${WORKDIR}/${file.name}`, bytes);
    written.set(file.name, bytes);
  }
  pyodide.FS.chdir(WORKDIR);
  return written;
}

const same = (a: Uint8Array, b: Uint8Array | undefined) =>
  b !== undefined && a.length === b.length && a.every((v, i) => v === b[i]);

/** Filene programmet lagde eller endret, øverst i arbeidsmappen. */
function collect(before: Map<string, Uint8Array>): WrittenFile[] {
  const found: WrittenFile[] = [];
  let names: string[];
  try {
    names = pyodide.FS.readdir(WORKDIR);
  } catch {
    return found; // Programmet slettet mappen.
  }
  const decoder = new TextDecoder("utf-8", { fatal: true });
  for (const name of names.sort()) {
    const path = `${WORKDIR}/${name}`;
    if (name.startsWith(".") || isDir(path)) continue;
    const bytes = pyodide.FS.readFile(path) as Uint8Array;
    if (same(bytes, before.get(name)) || bytes.length > MAX_FILE_BYTES) continue;
    let text: string | null = null;
    if (bytes.length <= MAX_TEXT_BYTES) {
      try {
        text = decoder.decode(bytes);
        if (text.includes("\0")) text = null;
      } catch {
        text = null;
      }
    }
    found.push({ name, text, bytes: text === null ? bytes : null });
  }
  return found;
}

/** Kjøringene går én om gangen; lastingen av pakker går utenfor køen. */
let queue = Promise.resolve();

async function run(id: number, code: string, files: UserFile[]) {
  const modules = files.filter((f) => f.name.endsWith(".py"));
  await loadImports(id, [code, ...modules.map((m) => m.text)]);
  const step = queue.then(() => execute(id, code, files, modules));
  queue = step.catch(() => undefined);
  await step;
}

function execute(id: number, code: string, files: UserFile[], modules: UserFile[]) {
  // Eleven stoppet mens koden ventet på pakker; grensesnittet har allerede gått videre.
  if (cancelled.delete(id)) return;
  current = id;
  if (shared) Atomics.store(new Int32Array(shared.interrupt), 0, 0);
  const before = prepare(files);
  const result = JSON.parse(
    runPy(
      code,
      modules.map((m) => m.name.slice(0, -3)),
    ),
  ) as Omit<Extract<FromWorker, { type: "done" }>, "type" | "id" | "files">;
  const written = collect(before);
  post(
    { type: "done", id, ...result, files: written },
    written.flatMap((f) => (f.bytes ? [f.bytes.buffer] : [])),
  );
}

function fail(message: ToWorker, error: unknown) {
  if (message.type === "init") post({ type: "fatal", message: String(error) });
  else if (message.type === "run")
    post({
      type: "done",
      id: message.id,
      interrupted: false,
      stoppedAt: null,
      error: {
        kind: "Error",
        message: String(error),
        detail: String(error),
        name: null,
        line: null,
        file: null,
        frames: 0,
        traceback: String(error),
      },
      files: [],
    });
}

self.onmessage = (event: MessageEvent<ToWorker>) => {
  const message = event.data;
  if (message.type === "cancel") {
    cancelled.add(message.id);
    return;
  }
  // init må være ferdig før noe kjører; kjøringer venter på køen selv.
  const work =
    message.type === "init"
      ? init(message.baseUrl, message.shared)
      : run(message.id, message.code, message.files);
  if (message.type === "init")
    queue = queue.then(() => work).catch((error) => fail(message, error));
  else void work.catch((error) => fail(message, error));
};
