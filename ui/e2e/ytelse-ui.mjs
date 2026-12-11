// Måler tiden i grensesnittet: fra en inndata (peker, tast, hjul) til bildet er tegnet, delt i
// motortid, transport med JSON-tolking og tid i hovedtråden. Et måleskript, ikke en test.
//
// pnpm -C ui e2e:ytelse [--gammel <dist>] [--ny <dist>] [--runder 5] [--steg 12]
//                       [--scenario drag] [--profil] [--ut <mappe>]
//
// --gammel   en annen `dist` (f.eks. en eldre utgave bygget med `vite build --outDir`); de to
//            kjøres annenhver gang mot samme motor. Uten den måles bare `--ny`.
// --ny       `dist` som måles (standard ui/dist)
// --runder   antall runder; hver runde kjører alle scenariene for hver utgave
// --steg     antall målte steg per bevegelse (dra, glider, celle, rulling, CAS)
// --scenario bare dette scenariet (navnene står i SCENARIOS); kan gjentas
// --profil   ta i tillegg en CPU-profil (DevTools) av hvert scenario, én gang per utgave, etter
//            rundene (for oppstart: den tredje oppstarten). Bruk et bygg med kildekart
//            (`vite build --sourcemap --minify false`).
// --spor     med --profil: ta i tillegg et spor (`.trace.json`, åpnes i DevTools) med stil- og
//            layoutomgangene og hvem som tvang dem fram
// --ut       mappen resultatene skrives til (standard en ny mappe i tmp)
//
// Motoren er testserveren bygget i release, så treg Rust ikke dominerer. Den sender motortiden i
// `Server-Timing` (crates/skolecas-api/examples/e2e_server.rs). Testfilene skrives av
// `bench_dokument -- --skriv` (middels.skcas: 100 objekter og 10 000 celler; ark.skcas: 10 000
// celler og en glider; stor.skcas: 5000 objekter og 10 000 celler). CAS-fila med
// 300 rader lages gjennom motoren første gang.
//
// Hvert steg måles fra inndataen. «Synlig» er første tegnede bilde etter kallene før opplesningen
// (a11y_view/a11y_speech hentes etter en rolig periode), «ferdig» etter alle kallene. Lagene
// gjelder «synlig»:
//   motor      tiden i motoren, med svaret som tekst (summen over kallene i steget)
//   transport  HTTP og lesing av svaret, uten motor og tolking
//   tolking    JSON.parse av svarene
//   hovedtråd  resten: fra inndata til første kall, mellom kallene og fra siste svar til første
//              bilde som er tegnet etterpå. Måles med et bilde-ur (rAF og en melding etter
//              tegningen), så den har en oppløsning på et bilde (ca. 16,7 ms).
//   cpu        skript, stil og layout i siden (DevTools `Performance.getMetrics`)
// Chromium er en tilnærming til WKWebView, og HTTP med én forbindelse per kall er ikke Tauri-kanalen
// appen bruker; sammenlign gammel mot ny, ikke de absolutte transporttallene mot appen.
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { loadavg, tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { start } from "./harness.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const ui = resolve(here, "..");
const root = resolve(ui, "..");

const { values } = parseArgs({
  args: process.argv.slice(2).filter((a) => a !== "--"),
  options: {
    gammel: { type: "string" },
    ny: { type: "string", default: join(ui, "dist") },
    runder: { type: "string", default: "5" },
    steg: { type: "string", default: "12" },
    scenario: { type: "string", multiple: true, default: [] },
    profil: { type: "boolean", default: false },
    spor: { type: "boolean", default: false },
    ut: { type: "string" },
  },
});
const rounds = Number(values.runder);
const steps = Number(values.steg);
if (!Number.isInteger(rounds) || rounds < 1 || !Number.isInteger(steps) || steps < 2) {
  throw new Error("--runder må være minst 1 og --steg minst 2");
}
const variants = [
  ...(values.gammel ? [{ name: "gammel", dist: resolve(values.gammel) }] : []),
  { name: "ny", dist: resolve(values.ny) },
];
const out = values.ut ? resolve(values.ut) : mkdtempSync(join(tmpdir(), "skolecas-ytelse-"));
mkdirSync(out, { recursive: true });

// Motoren og testfilene bygges før målingene, så ingen bygging går samtidig med dem.
function buildRelease() {
  const built = spawnSync(
    "cargo",
    [
      "build",
      "--release",
      "-p",
      "skolecas-api",
      "--example",
      "e2e_server",
      "--example",
      "bench_dokument",
      "--message-format=json",
    ],
    { cwd: root, encoding: "utf8", maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "inherit"] },
  );
  if (built.status !== 0) throw new Error("kunne ikke bygge testserveren i release");
  const executable = (name) =>
    built.stdout
      .split("\n")
      .filter((line) => line.includes(`"${name}"`))
      .map((line) => JSON.parse(line).executable)
      .find(Boolean);
  return { server: executable("e2e_server"), bench: executable("bench_dokument") };
}

const { server, bench } = buildRelease();
const fixtures = join(out, "filer");
// En kopi av serveren, så et bygg i arbeidstreet ikke bytter den ut under målingene.
process.env.E2E_SERVER_BIN = join(out, basename(server));
copyFileSync(server, process.env.E2E_SERVER_BIN);
if (spawnSync(bench, ["--skriv", fixtures], { stdio: "inherit" }).status !== 0) {
  throw new Error("kunne ikke skrive testfilene");
}
process.env.E2E_BROWSER = "chromium";
process.env.E2E_TRACE = "0";

/** Instrumentering i siden, lik for begge utgavene: kall, bilder og lange oppgaver. */
const INSTRUMENT = `(() => {
  const Y = { calls: [], frames: [], longtasks: [], t0: 0, armed: true };
  window.__ytelse = Y;
  const real = window.fetch.bind(window);
  window.fetch = async (input, init) => {
    const url = typeof input === "string" ? input : input.url;
    if (!String(url).endsWith("/rpc")) return real(input, init);
    let command = "?";
    let detail = "";
    try {
      const sent = JSON.parse(init.body);
      command = sent.command;
      // Utsnittet en tegneliste ble bedt om for, og antall uttrykk i en opplesning, så like og
      // ulike kall kan skilles i \`commands\`.
      const v = sent.args && sent.args.viewport;
      if (command === "draw_list" && v) {
        const box = [v.xmin, v.xmax, v.ymin, v.ymax].map((x) => x.toFixed(2)).join(",");
        detail = "(" + sent.args.view + " " + box + " " + v.widthPx + "x" + v.heightPx + ")";
      }
      if (command === "a11y_speech") detail = "(" + sent.args.texts.length + ")";
    } catch {}
    const call = { command, detail, start: performance.now() };
    Y.calls.push(call);
    const response = await real(input, init);
    call.headers = performance.now();
    const timing = response.headers.get("server-timing") || "";
    call.motor = Number((/motor;dur=([0-9.]+)/.exec(timing) || [])[1]);
    call.bytes = Number(response.headers.get("content-length") || 0);
    const text = response.text.bind(response);
    response.json = async () => {
      const body = await text();
      call.body = performance.now();
      const value = JSON.parse(body);
      call.parsed = performance.now();
      return value;
    };
    return response;
  };
  // Et bilde er tegnet når en melding sendt fra rAF kommer fram: den går etter tegningen.
  const channel = new MessageChannel();
  channel.port1.onmessage = () => {
    Y.frames.push(performance.now());
    if (Y.frames.length > 6000) Y.frames.splice(0, 3000);
  };
  const loop = () => { channel.port2.postMessage(0); requestAnimationFrame(loop); };
  requestAnimationFrame(loop);
  try {
    new PerformanceObserver((list) => {
      for (const e of list.getEntries()) Y.longtasks.push({ start: e.startTime, duration: e.duration });
    }).observe({ type: "longtask", buffered: true });
  } catch {}
  for (const type of ["pointerdown", "pointermove", "pointerup", "keydown", "wheel"]) {
    addEventListener(type, (e) => {
      if (Y.armed && Y.t0 === null) Y.t0 = e.timeStamp;
    }, true);
  }
  Y.arm = () => { Y.calls = []; Y.longtasks = []; Y.t0 = null; Y.armed = true; };
  // Opplesningen (a11y_view, a11y_speech) hentes etter en rolig periode (calmRevision), ikke for
  // bildet. «Synlig» stopper ved første slike kall; «ferdig» tar med alt. Lagringen av utsnittet
  // (set_view_state) sendes 200 ms etter siste endring (ui/src/prefs.ts) og endrer ikke bildet,
  // så den telles heller ikke med i «synlig».
  const calm = (c) => c.command.startsWith("a11y_");
  Y.collect = () => {
    Y.armed = false;
    const all = Y.calls.filter((c) => c.parsed !== undefined);
    const cut = all.findIndex(calm);
    const calls = (cut < 0 ? all : all.slice(0, cut)).filter((c) => c.command !== "set_view_state");
    const t0 = Y.t0 ?? (all[0] ? all[0].start : performance.now());
    const end = (list) => list.reduce((m, c) => Math.max(m, c.parsed), t0);
    const after = (time) => Y.frames.find((f) => f > time);
    const frame = after(end(calls));
    const done = after(end(all));
    const sum = (f) => calls.reduce((s, c) => s + f(c), 0);
    const net = sum((c) => c.parsed - c.start);
    const motor = sum((c) => c.motor || 0);
    const parse = sum((c) => c.parsed - c.body);
    const total = frame === undefined ? NaN : frame - t0;
    return {
      total,
      done: done === undefined ? NaN : done - t0,
      motor,
      transport: net - motor - parse,
      parse,
      main: total - net,
      bytes: sum((c) => c.bytes),
      calls: calls.length,
      commands: all.map((c) => c.command + c.detail + ":" + c.bytes + ":" + (c.motor || 0).toFixed(2)),
      longtask: Y.longtasks.filter((l) => l.start >= t0).reduce((s, l) => s + l.duration, 0),
      unfinished: Y.calls.length - all.length,
    };
  };
})();`;

/** Et testoppsett med instrumenteringen og DevTools-målingene. */
async function begin(t) {
  await t.reset();
  await t.page.context().addInitScript(INSTRUMENT);
  await t.reload();
  const cdp = await t.page.context().newCDPSession(t.page);
  await cdp.send("Performance.enable");
  t.cdp = cdp;
}

const CPU = { TaskDuration: "task", ScriptDuration: "script", LayoutDuration: "layout" };
async function cpu(t) {
  const { metrics } = await t.cdp.send("Performance.getMetrics");
  const result = { RecalcStyleDuration: 0 };
  for (const { name, value } of metrics) result[name] = value;
  return result;
}

/** Start CPU-profilen (--profil) og sporet (--spor) når scenariet venter på dem. */
async function startProfile(t) {
  if (t.profile !== "venter") return;
  await t.cdp.send("Profiler.enable");
  await t.cdp.send("Profiler.setSamplingInterval", { interval: 200 });
  await t.cdp.send("Profiler.start");
  if (values.spor) {
    t.trace = [];
    t.cdp.on("Tracing.dataCollected", ({ value }) => t.trace.push(...value));
    // Stil- og layoutomgangene med stakken til den som tvang dem fram.
    await t.cdp.send("Tracing.start", {
      categories:
        "devtools.timeline,disabled-by-default-devtools.timeline,disabled-by-default-devtools.timeline.stack",
      transferMode: "ReportEvents",
    });
  }
  t.profile = "går";
}

/** Stopp profilen og sporet, og skriv dem til `out`. */
async function stopProfile(t, name) {
  const { profile: data } = await t.cdp.send("Profiler.stop");
  writeFileSync(join(out, `${name}.cpuprofile`), JSON.stringify(data));
  if (!t.trace) return;
  const complete = new Promise((done) => t.cdp.once("Tracing.tracingComplete", done));
  await t.cdp.send("Tracing.end");
  await complete;
  writeFileSync(join(out, `${name}.trace.json`), JSON.stringify({ traceEvents: t.trace }));
  t.trace = undefined;
}

/** Mål ett steg: `act` gjør inndataen, og steget er ferdig når grensesnittet er ledig. */
async function measure(t, act) {
  await t.idle();
  await startProfile(t);
  await t.page.evaluate(() => window.__ytelse.arm());
  const before = await cpu(t);
  await act();
  await t.idle();
  const result = await t.page.evaluate(() => window.__ytelse.collect());
  const after = await cpu(t);
  for (const [name, key] of Object.entries(CPU)) result[key] = (after[name] - before[name]) * 1e3;
  result.style = (after.RecalcStyleDuration - before.RecalcStyleDuration) * 1e3;
  return result;
}

/** Legg en testfil i arbeidsmappen og åpn den som brukeren gjør (Ctrl+O). */
async function openFile(t, name, record) {
  copyFileSync(join(fixtures, name), join(t.work, name));
  await t.rpc("test_set_dialog_path", { name });
  const act = () => t.page.keyboard.press("Control+o");
  if (record) return measure(t, act);
  await t.idle();
  await act();
  await t.idle();
}

/** Lag CAS-fila med 300 rader én gang, gjennom motoren, og lagre den blant testfilene. */
async function makeCasFile(t) {
  await t.reset();
  for (let k = 1; k <= 300; k++) {
    const text =
      k % 3 === 0 ? `(x + ${k})^2` : k % 3 === 1 ? `${k}x^2 + 2x - ${k}` : `a_{${k}} = ${k}`;
    await t.rpc("cas_eval", { row: k, text, mode: "exact" });
  }
  await t.rpc("test_set_dialog_path", { name: "cas300.skcas" });
  await t.rpc("save", { saveAs: true });
  copyFileSync(join(t.work, "cas300.skcas"), join(fixtures, "cas300.skcas"));
}

const range = (n) => Array.from({ length: n }, (_, i) => i);

/** Scenariene. Hvert gir en liste med [navn på målingen, resultat]. */
const SCENARIOS = {
  async oppstart(t) {
    const results = [];
    // Siden er ny, så t0 er 0 og «synlig» regnes fra navigeringen startet, med lasting og kjøring
    // av buntene. CPU-tallene fra CDP følger ikke med over `reload` og står ikke her.
    for (let i = 0; i < 3; i++) {
      // --profil: siste oppstart profileres; de to første er oppvarming.
      if (i === 2) await startProfile(t);
      await t.page.reload();
      await t.tabs().waitFor();
      await t.idle();
      results.push([
        "oppstart til første skjerm",
        await t.page.evaluate(() => window.__ytelse.collect()),
      ]);
    }
    return results;
  },

  async apne(t) {
    return [
      ["åpne middels fil (100 objekter, 10 000 celler)", await openFile(t, "middels.skcas", true)],
      ["åpne regneark (10 000 celler)", await openFile(t, "ark.skcas", true)],
    ];
  },

  async drag(t) {
    await openFile(t, "middels.skcas");
    const results = [];
    // P_12 står i (-0.25, -0.25) i middels.skcas (bench_dokument.rs, `document_with`).
    const [x, y] = await t.screen(-0.25, -0.25);
    await t.page.mouse.move(x, y);
    results.push(["dra punkt: trykk", await measure(t, () => t.page.mouse.down())]);
    for (const i of range(steps)) {
      const at = [x + (i + 1) * 6, y + (i + 1) * 3];
      results.push(["dra punkt: steg", await measure(t, () => t.page.mouse.move(...at))]);
    }
    results.push(["dra punkt: slipp", await measure(t, () => t.page.mouse.up())]);
    return results;
  },

  async stor(t) {
    await openFile(t, "stor.skcas");
    const results = [];
    // P_418 står i (-1, -1) i stor.skcas (bench_dokument.rs, `document_with` med 1000 grupper:
    // gruppe g i (0,5 · (g mod 40) − 10, 0,5 · ⌊g / 40⌋ − 6)).
    const [x, y] = await t.screen(-1, -1);
    await t.page.mouse.move(x, y);
    results.push(["stor fil (5000 objekter): trykk", await measure(t, () => t.page.mouse.down())]);
    for (const i of range(steps)) {
      const at = [x + (i + 1) * 6, y - (i + 1) * 3];
      results.push([
        "stor fil (5000 objekter): flytte punkt",
        await measure(t, () => t.page.mouse.move(...at)),
      ]);
    }
    results.push(["stor fil (5000 objekter): slipp", await measure(t, () => t.page.mouse.up())]);
    return results;
  },

  async glider(t) {
    await openFile(t, "ark.skcas");
    const results = [];
    const [left, y] = await t.screen(-2, 1);
    // Sporet er 140 piksler fra -5 til 5; knotten står på 1.
    const at = (value) => left + ((value + 5) / 10) * 140;
    await t.page.mouse.move(at(1), y);
    results.push(["glidertrekk: trykk", await measure(t, () => t.page.mouse.down())]);
    for (const i of range(steps)) {
      const value = 1 + (i + 1) * 0.25;
      results.push(["glidertrekk: steg", await measure(t, () => t.page.mouse.move(at(value), y))]);
    }
    results.push(["glidertrekk: slipp", await measure(t, () => t.page.mouse.up())]);
    return results;
  },

  async celle(t) {
    await openFile(t, "ark.skcas");
    await t.show("Regneark");
    await t.page.locator('[data-cell="A1"]').waitFor();
    const results = [];
    for (const i of range(steps)) {
      await t.idle();
      await t.page.locator(`[data-cell="A${i + 2}"]`).click();
      await t.idle();
      await t.page.keyboard.type(String(100 + i));
      results.push(["skrive én celle", await measure(t, () => t.page.keyboard.press("Enter"))]);
    }
    return results;
  },

  async rulle(t) {
    await openFile(t, "ark.skcas");
    await t.show("Regneark");
    const box = await t.page.locator('[data-cell="C5"]').boundingBox();
    await t.page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    const results = [];
    for (const i of range(steps)) {
      const delta = i < steps / 2 ? 400 : -400;
      results.push(["rulle i regnearket", await measure(t, () => t.page.mouse.wheel(0, delta))]);
    }
    return results;
  },

  async cas(t) {
    await openFile(t, "cas300.skcas");
    const results = [];
    const field = t.field();
    for (const i of range(steps)) {
      await t.idle();
      await field.fill(`(x - ${i + 1})^3`);
      await t.idle();
      results.push(["CAS 300 rader: ny rad", await measure(t, () => field.press("Enter"))]);
    }
    // Merking med Ctrl/Cmd-klikk på synlige rader nederst i loggen.
    const rows = await t.casRows();
    for (const i of range(steps)) {
      const line = t.casLine(rows.length - 1 - (i % 6));
      await line.scrollIntoViewIfNeeded();
      const box = await line.boundingBox();
      await t.idle();
      await t.page.keyboard.down("ControlOrMeta");
      const result = await measure(t, () =>
        t.page.mouse.click(box.x + box.width - 40, box.y + box.height / 2),
      );
      await t.page.keyboard.up("ControlOrMeta");
      results.push(["CAS 300 rader: merke rad", result]);
    }
    return results;
  },

  async oppgave(t) {
    await openFile(t, "middels.skcas");
    const list = t.page.getByRole("tablist", { name: "Oppgave", exact: true });
    await t.press(t.page.getByRole("button", { name: "Ny oppgave", exact: true }));
    const results = [];
    for (let i = 0; i < Math.ceil(steps / 2); i++) {
      for (const [name, label] of [
        ["Oppgave 1", "bytte oppgave: til middels"],
        ["Oppgave 2", "bytte oppgave: til tom"],
      ]) {
        const tab = list.getByRole("tab", { name, exact: true });
        const box = await tab.boundingBox();
        await t.page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
        results.push([
          label,
          await measure(t, () => t.page.mouse.click(box.x + box.width / 2, box.y + box.height / 2)),
        ]);
      }
    }
    return results;
  },

  async dokument(t) {
    await openFile(t, "middels.skcas");
    const results = [];
    for (let i = 0; i < 3; i++) {
      results.push([
        "bytte dokument: middels til CAS-fil",
        await openFile(t, "cas300.skcas", true),
      ]);
      results.push([
        "bytte dokument: CAS-fil til middels",
        await openFile(t, "middels.skcas", true),
      ]);
    }
    return results;
  },
};

const chosen = values.scenario.length ? values.scenario : Object.keys(SCENARIOS);
const unknown = chosen.filter((s) => !(s in SCENARIOS));
if (unknown.length) throw new Error(`ukjente scenarioer: ${unknown.join(", ")}`);

/** Kjør scenariene for én utgave; feil i et scenario stopper ikke de andre. */
async function runVariant(variant, round, { profile = false } = {}) {
  process.env.E2E_DIST = variant.dist;
  const t = await start();
  const samples = [];
  try {
    for (const scenario of chosen) {
      try {
        await begin(t);
        // Profilen starter ved første målte steg, så oppsettet (åpne fila o.l.) ikke er med.
        t.profile = profile ? "venter" : undefined;
        const results = await SCENARIOS[scenario](t);
        if (t.profile === "går") await stopProfile(t, `${variant.name}-${scenario}`);
        results.forEach(([name, result], index) =>
          samples.push({ variant: variant.name, round, scenario, name, index, ...result }),
        );
        if (t.errors.length)
          console.log(
            `  ${variant.name} ${scenario}: feil i konsollen: ${t.errors.slice(0, 3).join(" | ")}`,
          );
      } catch (error) {
        console.log(`  ${variant.name} ${scenario}: feilet: ${String(error).split("\n")[0]}`);
        // Hva grensesnittet holdt på med: de siste kallene og et skjermbilde.
        const last = await t.page
          .evaluate(() =>
            window.__ytelse?.calls
              .slice(-15)
              .map((c) => `${c.command}${c.parsed === undefined ? " (venter)" : ""}`),
          )
          .catch(() => []);
        console.log(`    siste kall: ${last?.join(", ")}`);
        await t.page
          .screenshot({ path: join(out, `feil-${variant.name}-${scenario}-${round}.png`) })
          .catch(() => undefined);
        samples.push({ variant: variant.name, round, scenario, failed: String(error) });
      }
    }
  } finally {
    await t.stop();
  }
  return samples;
}

const quantile = (values, q) => {
  const v = [...values].sort((a, b) => a - b);
  return v.length ? v[Math.round((v.length - 1) * q)] : NaN;
};
const f = (v) => (Number.isFinite(v) ? (v >= 100 ? v.toFixed(0) : v.toFixed(1)) : "-");
/** Kommandoene som telles for seg i sammendraget (doble hentinger, opplesning). */
const COUNTED = ["ui_snapshot", "draw_list", "set_surface", "a11y_view", "a11y_speech"];
/** Kommandonavnet i en linje fra `commands` («draw_list(graphics …):bytes:motor»). */
const named = (line) => line.split(/[(:]/)[0];

/** Tabell: median / p95 / maks per måling og utgave, uten første steg av hver bevegelse. */
function summarize(samples) {
  const lines = [];
  const names = [...new Set(samples.filter((s) => s.name).map((s) => s.name))];
  lines.push(
    "måling | utgave | n | synlig median/p95/maks | motor | transport | tolking | hovedtråd | cpu skript/stil/layout | lange oppg. | kB | kall | ferdig",
  );
  const stats = [];
  for (const name of names) {
    for (const { name: variant } of variants) {
      const all = samples.filter((s) => s.name === name && s.variant === variant);
      // Første steg i en bevegelse er oppvarming; det står for seg når det finnes flere.
      const first = Math.min(...all.map((s) => s.index));
      const rest = all.filter((s) => s.index !== first || all.every((x) => x.index === first));
      if (!rest.length) continue;
      const med = (key) =>
        quantile(
          rest.map((s) => s[key]),
          0.5,
        );
      const total = rest.map((s) => s.total);
      const row = {
        name,
        variant,
        n: rest.length,
        total: [quantile(total, 0.5), quantile(total, 0.95), Math.max(...total)],
        motor: med("motor"),
        transport: med("transport"),
        parse: med("parse"),
        main: med("main"),
        done: med("done"),
        longtask: med("longtask"),
        script: med("script"),
        style: med("style"),
        layout: med("layout"),
        kb: med("bytes") / 1024,
        calls: med("calls"),
        // Alle kallene i steget, også opplesningen etter «synlig»: median per kommando.
        each: Object.fromEntries(
          COUNTED.map((command) => [
            command,
            quantile(
              rest.map((s) => (s.commands ?? []).filter((c) => named(c) === command).length),
              0.5,
            ),
          ]),
        ),
        allCalls: quantile(
          rest.map((s) => (s.commands ?? []).length),
          0.5,
        ),
        allKb:
          quantile(
            rest.map((s) =>
              (s.commands ?? []).reduce((sum, c) => sum + Number(c.split(":")[1]), 0),
            ),
            0.5,
          ) / 1024,
      };
      stats.push(row);
      lines.push(
        [
          name,
          variant,
          row.n,
          row.total.map(f).join(" / "),
          f(row.motor),
          f(row.transport),
          f(row.parse),
          f(row.main),
          [row.script, row.style, row.layout].map(f).join(" / "),
          f(row.longtask),
          f(row.kb),
          row.calls,
          f(row.done),
        ].join(" | "),
      );
    }
  }
  // Alle kallene i steget, også de etter «synlig» (median per steg).
  lines.push("", ["måling", "utgave", "alle kall", "kB alle", ...COUNTED].join(" | "));
  for (const row of stats) {
    const calls = Object.values(row.each);
    lines.push([row.name, row.variant, row.allCalls, f(row.allKb), ...calls].join(" | "));
  }
  return { text: lines.join("\n"), stats };
}

const started = Date.now();
const samples = [];
const loads = [];
// CAS-fila lages med den nye utgaven; den er den samme for begge (samme motor). Den tar et par
// minutter å lage (hver rad tolker radene over på nytt), så den gjenbrukes fra en tidligere kjøring
// med samme --ut.
if (!existsSync(join(fixtures, "cas300.skcas"))) {
  process.env.E2E_DIST = variants.at(-1).dist;
  const t = await start();
  try {
    await makeCasFile(t);
  } finally {
    await t.stop();
  }
}
for (let round = 1; round <= rounds; round++) {
  // Annenhver gang først: gammel–ny, ny–gammel, …
  const order = round % 2 ? variants : [...variants].reverse();
  for (const variant of order) {
    const load = loadavg()[0];
    const began = Date.now();
    samples.push(...(await runVariant(variant, round)));
    const seconds = (Date.now() - began) / 1000;
    loads.push({ round, variant: variant.name, load, seconds });
    console.log(
      `runde ${round} ${variant.name}: ${seconds.toFixed(0)} s, lastsnitt ${load.toFixed(2)}`,
    );
  }
  writeFileSync(join(out, "maalinger.json"), JSON.stringify({ samples, loads }, null, 1));
}
if (values.profil) {
  for (const variant of variants) await runVariant(variant, 0, { profile: true });
  console.log(`CPU-profilene ligger i ${out}`);
}
const { text, stats } = summarize(samples);
writeFileSync(join(out, "maalinger.json"), JSON.stringify({ samples, loads, stats }, null, 1));
writeFileSync(join(out, "sammendrag.txt"), `${text}\n`);
console.log(`\n${text}`);
console.log(
  `\n${rounds} runder på ${((Date.now() - started) / 1000).toFixed(0)} s. Resultatene ligger i ${out}`,
);
process.exit(samples.some((s) => s.failed) ? 1 : 0);
