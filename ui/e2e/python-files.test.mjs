// Flere filer: data (CSV, tekst) og egne moduler som faner, filer programmet skriver, og feil i moduler.
import assert from "node:assert/strict";
import { after, before, beforeEach, test } from "node:test";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { start } from "./python-harness.mjs";

let app;
before(async () => (app = await start()));
after(() => app?.stop());

const page = () => app.page;
// Startfila har «(startfil)» som skjult tillegg i det tilgjengelige navnet.
const tab = (name) => (name === "main.py" ? page().getByRole("tab", { name: /^main\.py( \(startfil\))?$/ }) : page().getByRole("tab", { name, exact: true }));
const tabNames = async () => (await page().locator(".python-head").getByRole("tab").allInnerTexts()).map((n) => n.replace(/\s*\(startfil\)$/, "").trim());
const button = (name) => page().getByRole("button", { name, exact: true });
const phase = () => page().locator(".python-panel").getAttribute("data-phase");

async function newFile(name, text) {
  await button("Ny fil").click();
  await page().getByLabel("Navn på fila").fill(name);
  await button("Lag").click();
  await tab(name).and(page().locator('[aria-selected="true"]')).waitFor();
  if (text) await app.setCode(text);
}

/** Bytt til en annen delapp og tilbake: panelet bygges opp på nytt, filene hentes fra dokumentet. */
async function remount() {
  await app.app("Graf");
  await app.app("Python");
  await app.ready();
}

async function runMain(code) {
  await tab("main.py").click();
  await app.setCode(code);
  await app.run();
  await app.finished();
}

// Hver test starter med tom kode og tomme filer, som i et nytt dokument.
beforeEach(() => app.fresh());

test("en CSV-fil ved siden av programmet kan leses med csv og numpy", async () => {
  await newFile("målinger.csv", "tid,temperatur\n0,20.5\n1,21.0\n2,22.5\n");
  // Datafiler er tekst: ingen Python-farger og ingen sanntidssjekk.
  assert.equal(await page().locator(".cm-content").getAttribute("aria-label"), "Kode, målinger.csv");
  await runMain(
    [
      "import csv",
      "import numpy as np",
      'with open("målinger.csv") as f:',
      "    rader = list(csv.DictReader(f))",
      'print(len(rader), rader[-1]["temperatur"])',
      'data = np.loadtxt("målinger.csv", delimiter=",", skiprows=1)',
      "print(data[:, 1].mean())",
    ].join("\n"),
  );
  assert.equal(await phase(), "done");
  assert.match(await app.output().innerText(), /3 22\.5\n21\.33/);
});

test("egne moduler kan importeres, og endringer gjelder ved neste kjøring", async () => {
  await newFile("hjelp.py", "def kvadrat(x):\n    return x * x");
  await runMain("import hjelp\nprint(hjelp.kvadrat(4))");
  assert.match(await app.output().innerText(), /^16$/m);
  await tab("hjelp.py").click();
  await app.setCode("def kvadrat(x):\n    return x ** 3");
  await runMain("import hjelp\nprint(hjelp.kvadrat(4))");
  assert.match(await app.output().innerText(), /^64$/m);
});

test("feil i en modul viser fila og linjen, og Gå til linje åpner fila", async () => {
  await newFile("hjelp.py", "def del_på(x):\n    return 10 / x");
  await runMain("import hjelp\nprint(hjelp.del_på(0))");
  assert.equal(await phase(), "error");
  const text = await app.output().innerText();
  assert.match(text, /Deling med null/);
  assert.match(text, /Gå til linje 2 i hjelp\.py/);
  await app.alerted().filter({ hasText: /Feil på linje 2 i hjelp\.py\./ }).waitFor();
  await button("Gå til linje 2 i hjelp.py").click();
  await tab("hjelp.py").and(page().locator('[aria-selected="true"]')).waitFor();
  assert.equal(await page().locator(".cm-activeLine").innerText(), "    return 10 / x");
  await page().locator(".cm-error-line").waitFor();
  assert.equal(await page().locator(".cm-error-line").count(), 1);
});

test("filer programmet skriver, blir faner; andre filer kan lastes ned", async () => {
  await runMain(
    [
      'with open("resultat.txt", "w") as f:',
      '    f.write("svaret er 42\\n")',
      "import matplotlib.pyplot as plt",
      "plt.plot([1, 2], [1, 2])",
      'plt.savefig("graf.png")',
    ].join("\n"),
  );
  const text = await app.output().innerText();
  assert.match(text, /Programmet lagde graf\.png\./);
  assert.match(text, /Programmet lagde resultat\.txt\./);
  await tab("resultat.txt").waitFor();
  // «Last ned» går gjennom Rust og systemets lagredialog (her: arbeidsmappen).
  const png = await app.written("graf.png", () => button("Last ned graf.png").click());
  assert.equal(png.subarray(1, 4).toString(), "PNG");
  await button("Vis resultat.txt").click();
  await tab("resultat.txt").and(page().locator('[aria-selected="true"]')).waitFor();
  assert.equal((await page().locator(".cm-line").first().innerText()).trim(), "svaret er 42");
  // Neste kjøring endrer fila; fanen viser den nye teksten.
  await runMain('with open("resultat.txt", "a") as f:\n    f.write("og mer\\n")');
  assert.match(await app.output().innerText(), /Programmet endret resultat\.txt\./);
  await tab("resultat.txt").click();
  assert.deepEqual((await page().locator(".cm-line").allInnerTexts()).map((l) => l.trim()).filter(Boolean), [
    "svaret er 42",
    "og mer",
  ]);
});

test("filnavn som ikke kan brukes, gir en melding; filer kan slettes med bekreftelse", async () => {
  await button("Ny fil").click();
  await page().getByLabel("Navn på fila").fill("virus.exe");
  await button("Lag").click();
  await page().getByRole("alert").filter({ hasText: /må slutte på \.py, \.csv/ }).waitFor();
  assert.equal(await page().getByLabel("Navn på fila").getAttribute("aria-invalid"), "true");
  await page().getByLabel("Navn på fila").fill("main.py");
  await button("Lag").click();
  await page().getByRole("alert").filter({ hasText: /finnes allerede en fil som heter main\.py/ }).waitFor();
  await page().keyboard.press("Escape");
  assert.ok(await button("Ny fil").evaluate((el) => el === document.activeElement));

  await newFile("data.txt", "1 2 3");
  await button("Program: åpne, eksporter og del").click();
  await page().getByRole("menuitem", { name: "Slett data.txt" }).click();
  await button("Slett").click();
  assert.equal(await tab("data.txt").count(), 0);
  assert.equal(await tab("main.py").getAttribute("aria-selected"), "true");
  await remount();
  assert.equal(await tab("data.txt").count(), 0);
});

test("filene huskes i dokumentet, og piltastene flytter mellom fanene", async () => {
  await newFile("a.csv", "x\n1");
  await newFile("b.txt", "hei");
  await remount();
  assert.deepEqual(await tabNames(), ["main.py", "a.csv", "b.txt"]);
  await tab("main.py").focus();
  await page().keyboard.press("ArrowRight");
  assert.equal(await tab("a.csv").getAttribute("aria-selected"), "true");
  assert.ok(await tab("a.csv").evaluate((el) => el === document.activeElement));
  assert.equal(await page().locator(".cm-line").first().innerText(), "x");
  await page().keyboard.press("End");
  assert.equal(await tab("b.txt").getAttribute("aria-selected"), "true");
  assert.equal(await page().locator(".cm-line").first().innerText(), "hei");
  const panel = page().getByRole("tabpanel");
  assert.equal(await panel.getAttribute("aria-labelledby"), await tab("b.txt").getAttribute("id"));
  await page().keyboard.press("Home");
  assert.equal(await tab("main.py").getAttribute("aria-selected"), "true");
});

test("hent en fil fra maskinen", async () => {
  // Filvelgeren er Rusts; testserveren svarer med en fil i arbeidsmappen.
  writeFileSync(join(app.work, "priser.csv"), "vare,pris\nmelk,25\n");
  await app.rpc("test_set_dialog_path", { name: "priser.csv" });
  await button("Ny fil").click();
  await button("Hent fra maskinen …").click();
  await tab("priser.csv").and(page().locator('[aria-selected="true"]')).waitFor();
  await runMain('import csv\nprint(list(csv.reader(open("priser.csv")))[1])');
  assert.match(await app.output().innerText(), /\['melk', '25'\]/);
});

test("Program-menyen: åpne et program (.py) fra maskinen", async () => {
  writeFileSync(join(app.work, "eget.py"), 'print("fra fil")\n');
  await app.rpc("test_set_dialog_path", { name: "eget.py" });
  await button("Program: åpne, eksporter og del").click();
  await page().getByRole("menuitem", { name: "Åpne .py …" }).click();
  await page().locator(".cm-content").getByText('print("fra fil")').waitFor();
  await app.run();
  await app.finished();
  assert.match(await app.output().innerText(), /fra fil/);
});

test("Program-menyen: eksporter som .py gjennom filvelgeren", async () => {
  await app.setCode('print("eksport")');
  const bytes = await app.written("min.py", async () => {
    await button("Program: åpne, eksporter og del").click();
    await page().getByRole("menuitem", { name: "Eksporter som .py …" }).click();
  });
  assert.equal(bytes.toString("utf8"), 'print("eksport")');
});

test("en fil som ikke kan brukes, gir en melding fra Rust", async () => {
  writeFileSync(join(app.work, "virus.exe"), "x");
  await app.rpc("test_set_dialog_path", { name: "virus.exe" });
  await button("Ny fil").click();
  await button("Hent fra maskinen …").click();
  await app.alerted().filter({ hasText: /virus\.exe/ }).waitFor();
  assert.equal(await tab("virus.exe").count(), 0);
});

test("filene lagres i dokumentet og følger med en .skcas-fil", async () => {
  await newFile("data.csv", "x\n1");
  await tab("main.py").click();
  await app.setCode("print(42)");
  // Lagre venter på det eleven nettopp har skrevet (ingen venting på tidtakeren i panelet).
  await app.rpc("test_set_dialog_path", { name: "py.skcas" });
  await page().keyboard.press("Control+s");
  await app.until(async () => (await page().title()) === "py – SkoleCAS", "lagringen");
  await app.menu("Ny");
  await app.until(async () => (await app.rpc("python_files")).files.length === 0, "tomt dokument");
  // «Ny» gir CAS; Python-delappen er tom.
  await app.app("Python");
  await app.ready();
  assert.deepEqual(await tabNames(), ["main.py"]);
  await page().keyboard.press("Control+o");
  await app.until(async () => (await app.rpc("python_files")).files.length === 2, "åpningen");
  await app.ready();
  assert.deepEqual(await tabNames(), ["main.py", "data.csv"]);
  await page().locator(".cm-content").waitFor();
  assert.equal((await page().locator(".cm-line").first().innerText()).trim(), "print(42)");
});

test("ingen feil i konsollen", () => {
  assert.deepEqual(app.errors, []);
});
