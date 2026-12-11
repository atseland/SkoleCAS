// Filer og appdata: meldingene om skadede filer og dokumenter fra nyere versjoner.
import assert from "node:assert/strict";
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("Filer og appdata", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const notice = () => t.page.getByRole("alert");

  it("melder fra om et skadet verktøybibliotek og tar vare på fila", async () => {
    const data = join(t.work, "data");
    mkdirSync(data, { recursive: true });
    writeFileSync(join(data, "tools.json"), "[{ avkuttet");
    await t.rpc("test_restart");
    await t.reload();
    await notice().filter({ hasText: "«tools.json»" }).waitFor();
    assert.match(await notice().innerText(), /«tools\.damaged»/);
    assert.equal(readFileSync(join(data, "tools.damaged"), "utf8"), "[{ avkuttet");
    assert.ok(!existsSync(join(data, "tools.json")));
    // Meldingen gis én gang.
    await t.reload();
    assert.equal(await notice().count(), 0);
  });

  it("avviser en fil i format 2.x med en lesbar melding", async () => {
    const fixture = new URL(
      "../../crates/skolecas-api/tests/data/format_2_0.skcas",
      import.meta.url,
    );
    copyFileSync(fixture, join(t.work, "gammel.skcas"));
    await t.rpc("test_set_dialog_path", { name: "gammel.skcas" });
    await t.page.keyboard.press("Control+o");
    await notice().filter({ hasText: "filformat 2.0 leses ikke lenger" }).waitFor();
    assert.match(await notice().innerText(), /Ugyldig dokument: filformat 2\.0 leses ikke lenger/);
    assert.doesNotMatch(await notice().innerText(), /error\.|formatTooOld/);
  });

  it("lagrer og åpner et dokument med en lang liste", async () => {
    const items = Array.from({ length: 600 }, (_, k) => `${k}.5`).join(", ");
    const { status } = await t.rpc("eval_input", { text: `L = {${items}}` });
    assert.equal(status, "ok");
    await t.rpc("test_set_dialog_path", { name: "liste.skcas" });
    assert.deepEqual(await t.rpc("save", { saveAs: true }), { done: true });
    await t.rpc("new_document");
    await t.reload();
    await t.page.keyboard.press("Control+o");
    await t.until(() => t.named("L"), "at lista er åpnet igjen");
    assert.equal(await notice().count(), 0);
  });
});
