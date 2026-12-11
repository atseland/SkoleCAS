// Selvtest av den ekte appen i selvtestmodus (SKOLECAS_SELFTEST=1, se src-tauri/src/selftest.rs og
// docs/python-selvtest.md): isolering (COOP/COEP), delt minne, WebAssembly under CSP, hele
// Python-kjøringen, og akseptscenarioet gjennom motoren. Resultatet sendes til Rust, som skriver
// det til terminalen og avslutter. Lastes bare når skallet svarer på `selftest_config`.
import { invoke } from "@tauri-apps/api/core";
import { api } from "../api";
import { refresh } from "../state";
import { call } from "../transport";
import probe from "../python/sandbox_probe.py?raw";
import { itemAt } from "../arrays";
import { type FigureData, PythonRunner } from "../python/runner";
import type { ObjectDto, PythonSent, Snapshot } from "../generated/dto";

interface Check {
  name: string;
  ok: boolean;
  detail: string;
  ms: number;
}
const checks: Check[] = [];
const log = (line: string) => void invoke("selftest_log", { line }).catch(() => undefined);

// Selvtesten skal aldri skrive i brukerens egne innstillinger (localStorage er felles for appen).
Storage.prototype.setItem = () => undefined;
Storage.prototype.removeItem = () => undefined;
Storage.prototype.clear = () => undefined;

async function check(name: string, test: () => Promise<string | void> | string | void) {
  const start = performance.now();
  let result: Check;
  try {
    result = { name, ok: true, detail: (await test()) ?? "", ms: 0 };
  } catch (error) {
    result = { name, ok: false, detail: String(error), ms: 0 };
  }
  result.ms = Math.round(performance.now() - start);
  checks.push(result);
  log(`${result.ok ? "ok  " : "FEIL"} ${name} ${result.detail} (${result.ms} ms)`);
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
let stdout = "";
let figures = 0;
/** Dataene i den siste figuren, slik «Send til grafikk» får dem. */
let figureData: FigureData | null = null;
let answerWith = "";
const runner: PythonRunner = new PythonRunner(new URL("pyodide/", document.baseURI).href, {
  output: (_stream, text) => (stdout += text),
  figure: (_png, _width, _height, _description, data) => {
    figures++;
    figureData = data;
  },
  input: () => runner.answer(answerWith),
  debug: (text) => log(`  worker: ${text}`),
});
async function run(code: string) {
  stdout = "";
  const result = await runner.run(code);
  if (result.error) throw new Error(result.error.traceback);
  return result;
}

const numbers = (text: string) =>
  (text.match(/-?\d+(?:[.,]\d+)?(?:e-?\d+)?/gi) ?? []).map((n) => Number(n.replace(",", ".")));
/** Verdien motoren viser for objektet (ikke definisjonen). */
function valueText(o: ObjectDto): string {
  const shown = o.result.at(-1)?.value.text ?? o.decimalValue?.text ?? o.exactValue?.text;
  if (shown === undefined) throw new Error(`ingen verdi: ${JSON.stringify(o)}`);
  return shown;
}
/** Et punkt `(x, y)` fra objektets verdi. */
function pointOf(o: ObjectDto): [number, number] {
  const n = numbers(valueText(o));
  if (n.length < 2) throw new Error(`ikke et punkt: ${valueText(o)}`);
  return [n[0], n[1]];
}
async function input(text: string): Promise<ObjectDto> {
  const r = await api.evalInput(text);
  if (r.status !== "ok") throw new Error(`${text}: ${r.code} ${r.message}`);
  log(`  ${text}  ->  ${r.object.result.map((l) => l.value.text).join(" | ")}`);
  return r.object;
}
const near = (a: number, b: number, tol: number, what: string) => {
  if (!(Math.abs(a - b) <= tol)) throw new Error(`${what}: ${a} er ikke ${b} (±${tol})`);
};

async function platform() {
  await check("cross-origin-isolert", () => {
    if (!globalThis.crossOriginIsolated) throw new Error("crossOriginIsolated er false");
  });
  await check("global SharedArrayBuffer (opplysning)", () =>
    typeof SharedArrayBuffer === "function" ? "finnes" : "mangler, delt WebAssembly-minne brukes",
  );
  await check("delt minne via shared.ts, Atomics.wait/notify mellom tråder", async () => {
    const { sharedMemory } = await import("../python/shared");
    const buffer = sharedMemory(64 * 1024);
    if (!buffer) throw new Error("sharedMemory ga null");
    const kind = Object.prototype.toString.call(buffer);
    const worker = new Worker(new URL("./atomics-worker.ts", import.meta.url), { type: "module" });
    const done = new Promise<string>((resolve) => {
      worker.onmessage = (e) => {
        if (e.data === "venter") {
          const cells = new Int32Array(buffer);
          Atomics.store(cells, 1, 42);
          Atomics.store(cells, 0, 1);
          Atomics.notify(cells, 0);
        } else resolve(String(e.data));
      };
      worker.onerror = (e) => resolve(`feil: ${e.message}`);
    });
    worker.postMessage(buffer);
    const reply = await Promise.race([done, sleep(6000).then(() => "tidsavbrudd")]);
    worker.terminate();
    if (reply !== "ok:42") throw new Error(`${kind} ${reply}`);
    return `${kind} ${reply}`;
  });
  await check("WebAssembly under CSP", async () => {
    await WebAssembly.compile(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]));
  });
  await check("fetch utenfor appen blokkeres", async () => {
    try {
      await fetch("https://example.com/");
    } catch {
      return "blokkert";
    }
    throw new Error("fetch til example.com gikk gjennom");
  });
  await check("IPC til motoren med headerne (ui_snapshot)", async () => {
    // Uten merker er objektlisten hel (`kind: "all"`).
    const snapshot = await call<Snapshot>("ui_snapshot", {});
    if (snapshot.objects.kind !== "all") throw new Error("objektlisten var ikke hel");
    return `${snapshot.objects.items.length} objekter`;
  });
  await check("IPC til motoren (eval_input)", async () => {
    const o = await input("a = 2 + 3");
    near(numbers(valueText(o))[0], 5, 0, "2 + 3");
    await api.deleteObject(o.id);
  });
}

async function python() {
  await check("Pyodide starter", async () => {
    await runner.start();
    return `Python ${runner.python}`;
  });
  await check("delt minne i kjøringen (canShareMemory)", () => {
    if (!runner.canShareMemory) throw new Error("kjøringen bruker ikke delt minne");
  });
  await check("print", async () => {
    await run('print("hei fra SkoleCAS")');
    if (!stdout.includes("hei fra SkoleCAS")) throw new Error(JSON.stringify(stdout));
  });
  await check("input() via delt minne", async () => {
    answerWith = "Ada";
    await run('navn = input("Navn? ")\nprint("Hei,", navn)');
    if (!stdout.includes("Hei, Ada")) throw new Error(JSON.stringify(stdout));
  });
  await check("Stopp gir KeyboardInterrupt (10 ganger på rad)", async () => {
    const times: number[] = [];
    for (let i = 0; i < 10; i++) {
      const running = runner.run("while True:\n    pass");
      await sleep(50 + ((i * 37) % 250));
      const before = performance.now();
      runner.stop();
      const result = await running;
      const ms = Math.round(performance.now() - before);
      if (!result.interrupted) throw new Error(`forsøk ${i + 1}: ikke avbrutt`);
      if (ms > 1500) throw new Error(`forsøk ${i + 1}: omstart i stedet for avbrudd (${ms} ms)`);
      times.push(ms);
    }
    return `høyst ${Math.max(...times)} ms`;
  });
  for (const [name, code] of [
    ["numpy", "import numpy as np\nprint(int(np.arange(4).sum()))"],
    // contourpy importeres eksplisitt: matplotlib starter uten den, men konturplott trenger den.
    [
      "matplotlib",
      "import contourpy\nimport matplotlib.pyplot as plt\nplt.plot([1, 2], [3, 4])\nplt.show()",
    ],
    [
      "scipy",
      "from scipy.stats import linregress\nprint(round(linregress([1, 2, 3], [2, 4, 6]).slope, 3))",
    ],
  ]) {
    await check(`import ${name}`, async () => {
      figures = 0;
      await run(code);
      if (name === "matplotlib" && figures !== 1) throw new Error(`${figures} figurer`);
    });
  }
  await check("Python-sandkassen: ingen nett eller varig lagring", async () => {
    // Samme forsøk som e2e/python-sandbox.test.mjs. Nettet er også sperret av CSP på workeren.
    await run(
      `import sys, types\nprobe = types.ModuleType("probe")\nexec(${JSON.stringify(probe)}, probe.__dict__)\n` +
        `sys.modules["probe"] = probe\nprobe.start("https://example.com/")`,
    );
    let report = "";
    for (let i = 0; i < 40 && !report.includes("DONE"); i++) {
      await sleep(250);
      await run("import probe\nprint(probe.report())");
      report = stdout;
    }
    const failed = report.split("\n").filter((line) => line.startsWith("FAIL"));
    if (!report.includes("DONE") || failed.length > 0)
      throw new Error(failed.join("; ") || `uferdig: ${report}`);
    return `${report.split("\n").filter((l) => l.startsWith("PASS")).length} forsøk stoppet`;
  });
  await check("Ruff-sjekken laster", async () => {
    const [ruff, wasm] = await Promise.all([
      import("@astral-sh/ruff-wasm-web"),
      import("@astral-sh/ruff-wasm-web/ruff_wasm_bg.wasm?url"),
    ]);
    await ruff.default({ module_or_path: wasm.default });
    const workspace = new ruff.Workspace(
      { lint: { select: ["F821"] } },
      ruff.PositionEncoding.Utf16,
    );
    const found = workspace.check("radius = 2\nprint(raduis)") as { code: string }[];
    if (found.length !== 1 || found[0].code !== "F821") throw new Error(JSON.stringify(found));
    return `Ruff ${ruff.Workspace.version()}`;
  });
}

/** Tallene i akseptscenarioet: målepunkter som ligger nær en rett linje. */
const X = [1, 2, 3, 4, 5];
const Y = [2.1, 3.9, 6.2, 7.8, 10.1];

async function scenario() {
  await check("(a) Python-program med plot og scatter kjøres", async () => {
    figures = 0;
    figureData = null;
    await run(
      `import matplotlib.pyplot as plt\nx = ${JSON.stringify(X)}\ny = ${JSON.stringify(Y)}\n` +
        'plt.plot(x, y, label="måling")\nplt.scatter(x, y)\nplt.legend()\nplt.show()',
    );
    if (figures !== 1) throw new Error(`${figures} figurer`);
  });
  let created: string[] = [];
  await check(
    "(a) python_to_graphics med dataene fra figuren (som «Send til grafikk»)",
    async () => {
      const data = figureData;
      if (!data) throw new Error("figuren ga ingen data");
      const shape = data.series.map((s) => `${s.kind}:${s.name}:${s.points.length}`).join(", ");
      log(`  figurdata: ${shape}; utsnitt ${JSON.stringify(data.view)}`);
      if (data.series.length !== 2) throw new Error(`forventet linje og punktsett, fikk ${shape}`);
      const sent = await call<PythonSent>("python_to_graphics", {
        series: data.series,
        view: data.view ?? undefined,
      });
      created = sent.created;
      if (created.length < 2) throw new Error(JSON.stringify(sent));
      return `laget ${created.join(", ")}`;
    },
  );
  const line = created.find((n) => n.endsWith("Linje")) ?? "målingLinje";
  const list = created.find((n) => !n.endsWith("Linje")) ?? "måling";
  await check("(a) PunktPå på polylinjen ligger på linjestykket", async () => {
    const p = pointOf(await input(`P = PunktPå(${line}, 0.5)`));
    // Polylinjen er rett mellom målepunktene; punktet må ligge på den.
    let k = 0;
    while (k < X.length - 2 && p[0] > X[k + 1]) k++;
    const t = (p[0] - X[k]) / (X[k + 1] - X[k]);
    near(p[1], Y[k] + t * (Y[k + 1] - Y[k]), 0.01, "y på polylinjen");
    return `(${p[0]}, ${p[1]})`;
  });
  await check("(a) RegLin på punktlisten gir minstekvadraters linje", async () => {
    const n = X.length;
    const mx = X.reduce((a, b) => a + b) / n;
    const my = Y.reduce((a, b) => a + b) / n;
    const slope =
      X.reduce((s, x, i) => s + (x - mx) * (Y[i] - my), 0) /
      X.reduce((s, x) => s + (x - mx) ** 2, 0);
    const o = await input(`R = RegLin(${list})`);
    const shown = valueText(o);
    // Svaret er på formen «1.99x + 0.09»; tegnet foran konstantleddet hører til tallet.
    const groups =
      shown
        .replace(/[\s*]+/g, "")
        .match(/(-?[\d.]+)x([+-][\d.]+)?/)
        ?.slice(1) ?? [];
    // Konstantleddet er en valgfri gruppe, så `b` kan mangle.
    const a = itemAt(groups, 0);
    const b = itemAt(groups, 1);
    near(Number(a), slope, 0.01, "stigningstall");
    near(Number(b ?? 0), my - slope * mx, 0.01, "konstantledd");
    return `${shown} (venter ${slope.toFixed(3)}x + ${(my - slope * mx).toFixed(3)})`;
  });
  await check("(b) NLøsODE(y' = y; 0, 1, 2) er et sted med PunktPå", async () => {
    const p = await input("ode = NLøsODE(y' = y; 0, 1, 2)");
    if (p.kind !== "locus") throw new Error(`type ${p.kind}`);
    const q = pointOf(await input("Q = PunktPå(ode, 0.5)"));
    near(q[1], Math.exp(q[0]), 0.01, "y = e^x på banen");
  });
  await check("(b) Skjæring av stedet med x = 1 gir ca. (1, e)", async () => {
    await input("lodd: x = 1");
    const s = pointOf(await input("S = Skjæring(ode, lodd)"));
    near(s[0], 1, 1e-3, "x");
    near(s[1], Math.E, 1e-3, "y");
    return `(${s[0]}, ${s[1]})`;
  });
}

export async function selftest() {
  const config = await invoke<{ dir: string; hold: number }>("selftest_config");
  log(`datamappe: ${config.dir}`);
  log(`UA: ${navigator.userAgent}`);
  await platform();
  await python();
  await scenario();
  // Grensesnittet viser det motoren nå har (til skjermbilde).
  await refresh();
  if (config.hold > 0) {
    log(`vinduet står igjen i ${config.hold} s`);
    await sleep(config.hold * 1000);
  }
}

selftest()
  .catch((error) =>
    checks.push({ name: "selvtesten krasjet", ok: false, detail: String(error), ms: 0 }),
  )
  .finally(() => void invoke("selftest_report", { userAgent: navigator.userAgent, checks }));
