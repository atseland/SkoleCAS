// Sandkassen rundt elevkode i Python-workeren: ingen vei til nettet utenfor appen og ingen varig
// lagring i nettleseren, også ikke over eksamensovergangen, mens pakker fra appen fortsatt lastes.
// Siden har samme CSP som appen (e2e_server legger den på alle svar, også på workerskriptet).
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFileSync } from "node:fs";
import { after, before, beforeEach, test } from "node:test";
import { start } from "./python-harness.mjs";
import { EXAM_SKIP } from "./exam-off.mjs";

const probe = readFileSync(new URL("../src/python/sandbox_probe.py", import.meta.url), "utf8");
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

// Et annet opphav (annen port) som slipper alt gjennom: kommer forespørselen fram, er sperra brutt.
const hits = [];
const foreign = createServer((req, res) => {
  hits.push(`${req.method} ${req.url}`);
  res.writeHead(200, {
    "Access-Control-Allow-Origin": "*",
    "Cross-Origin-Resource-Policy": "cross-origin",
    "Content-Type": "text/javascript",
  });
  res.end("export default 1;");
});
foreign.on("upgrade", (req, socket) => {
  hits.push(`UPGRADE ${req.url}`);
  socket.destroy();
});
await new Promise((done) => foreign.listen(0, "127.0.0.1", done));
const target = `http://127.0.0.1:${foreign.address().port}/`;

let app;
before(async () => (app = await start()));
after(async () => {
  await app?.stop();
  foreign.close();
});
beforeEach(async () => {
  hits.length = 0;
  await app.fresh();
});

async function runProgram(code) {
  await app.setCode(code);
  await app.run();
  await app.finished();
  return app.output().innerText();
}

/** Kjør forsøkene og gi rapporten (en linje per forsøk). */
async function sandboxReport() {
  await runProgram(
    `import sys, types\nprobe = types.ModuleType("probe")\nexec(${JSON.stringify(probe)}, probe.__dict__)\n` +
      `sys.modules["probe"] = probe\nprobe.start(${JSON.stringify(target)})`,
  );
  let report = "";
  for (let i = 0; i < 40 && !report.includes("DONE"); i++) {
    await sleep(250);
    report = await runProgram("import probe\nprint(probe.report())");
  }
  return report;
}

/** Alt nettleseren har lagret for opphavet, sett fra selve siden. */
const stored = () =>
  app.page.evaluate(async () => {
    const root = await navigator.storage.getDirectory();
    const opfs = [];
    for await (const [name] of root.entries()) opfs.push(name);
    return {
      databases: (await indexedDB.databases()).map((d) => d.name),
      caches: await caches.keys(),
      opfs,
      local: Object.keys(localStorage),
      session: Object.keys(sessionStorage),
      cookie: document.cookie,
    };
  });

test("elevkode når ikke nettet eller varig lagring, og lagrene er tomme etterpå", async () => {
  const report = await sandboxReport();
  const lines = report.split("\n");
  assert.ok(lines.includes("DONE"), report);
  assert.deepEqual(
    lines.filter((l) => l.startsWith("FAIL")),
    [],
    report,
  );
  assert.ok(lines.filter((l) => l.startsWith("PASS")).length >= 15, report);
  assert.deepEqual(hits, [], "noe nådde det andre opphavet");
  // Etterpå ligger det ingenting i nettleserens lagre.
  const found = await stored();
  assert.deepEqual(found.databases, []);
  assert.deepEqual(found.caches, []);
  assert.deepEqual(found.opfs, []);
  assert.deepEqual(found.local, []);
  assert.deepEqual(found.session, []);
  assert.equal(found.cookie, "");
});

test("pakker fra appen lastes fortsatt etter at sperra er på", async () => {
  const out = await runProgram("import numpy as np\nprint(int(np.arange(5).sum()))");
  assert.match(out, /10/);
  const scipy = await runProgram(
    "from scipy.stats import linregress\nprint(round(linregress([1, 2, 3], [2, 4, 6]).slope, 3))",
  );
  assert.match(scipy, /2\.0/);
  assert.deepEqual(hits, []);
});

test("det eleven la igjen før eksamen kan ikke leses tilbake i eksamen", {
  skip: EXAM_SKIP,
}, async () => {
  // Før eksamen: tilstand i workeren på alle måter elevkode kan nå.
  await runProgram(
    [
      "import builtins, js, sys",
      "js.globalThis.hemmelig = 'fra-for-eksamen'",
      "builtins.hemmelig = 'fra-for-eksamen'",
      "open('/tmp/hemmelig.txt', 'w').write('fra-for-eksamen')",
      "open('hemmelig.txt', 'w').write('fra-for-eksamen')",
      "print('skrevet')",
    ].join("\n"),
  );
  assert.match(await app.output().innerText(), /skrevet/);

  // Eksamen starter bare fra et lagret dokument.
  await app.rpc("test_set_dialog_path", { name: "før.skcas" });
  await app.page.keyboard.press("Control+s");
  await app.until(async () => !(await app.rpc("document_state")).dirty, "lagringen");
  // Eksamensstart laster siden på nytt, og det er det som tar workeren med seg.
  await app.menu("Start eksamensmodus …");
  const start = app.dialog("Starte eksamensmodus?");
  // Testen limer inn programmene sine.
  await start
    .getByRole("checkbox", { name: "Sperr innliming av tekst fra andre programmer" })
    .uncheck();
  await start.getByRole("button", { name: "Start eksamensmodus" }).click();
  await app.page.getByRole("region", { name: "Eksamensmodus" }).waitFor();
  await app.idle();
  await app.app("Python");
  await app.ready();
  const found = await stored();
  assert.deepEqual(
    [found.databases, found.caches, found.opfs, found.local, found.session],
    [[], [], [], [], []],
  );
  const out = await runProgram(
    [
      "import builtins, js, os",
      "print('globalThis:', getattr(js.globalThis, 'hemmelig', None))",
      "print('builtins:', getattr(builtins, 'hemmelig', None))",
      "print('tmp:', os.path.exists('/tmp/hemmelig.txt'))",
      "print('cwd:', os.path.exists('hemmelig.txt'))",
      "print('indexedDB:', getattr(js, 'indexedDB', None), 'caches:', getattr(js, 'caches', None), 'storage:', getattr(js.navigator, 'storage', None))",
    ].join("\n"),
  );
  assert.match(out, /globalThis: None/);
  assert.match(out, /builtins: None/);
  assert.match(out, /tmp: False/);
  assert.match(out, /cwd: False/);
  assert.match(out, /indexedDB: None caches: None storage: None/);
  await app.rpc("exam_end");
});
