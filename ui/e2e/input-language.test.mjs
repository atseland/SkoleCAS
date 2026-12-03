// Inntastingsspråket i planet: navngitte likninger («k: …») og argumenter skrevet rett inn i
// kommandoene.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("Inntastingsspråket", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(() => assert.deepEqual(t.errors, [], "feil i konsollen"));

  const typeAll = async (...texts) => {
    for (const text of texts) await t.type(text);
  };
  const points = async () => (await t.objects()).filter((o) => o.kind === "point");
  const coordinates = (object) =>
    (object.decimalValue?.text ?? object.text.replace(/^.*= /, ""))
      .replace(/^\(|\)$/g, "")
      .split(/[,;] /)
      .map(Number);
  const near = (actual, expected) => assert.ok(Math.abs(actual - expected) < 1e-6, `${actual} != ${expected}`);
  const rowFor = (text) => t.page.locator(`[data-row][aria-label="Objekt ${text}"]`);

  it("gir en likning et navn med kolon, som kan brukes i kommandoer", async () => {
    await t.type("k: x^2/16 + y^2/4 = 1");
    const k = await t.named("k");
    assert.equal(k.kind, "conic");
    assert.equal(k.text, "k: x^2/16 + y^2/4 = 1");
    await rowFor("k: x^2/16 + y^2/4 = 1").waitFor();

    await t.type("Skjæring(k, y = x/2 + 1)");
    const found = await points();
    assert.equal(found.length, 2);
    for (const p of found) {
      const [x, y] = coordinates(p);
      near(x * x / 16 + y * y / 4, 1);
      near(y, x / 2 + 1);
    }
    // Den skrevne linjen blir ikke et eget objekt.
    assert.equal((await t.objects()).length, 3);
  });

  it("forklarer kolon når likningen navngis med likhetstegn", async () => {
    const field = t.page.getByRole("combobox", { name: "Inntasting" });
    await field.fill("k = x^2/16 + y^2/4 = 1");
    await field.press("Enter");
    await t.page.getByRole("alert").getByText("Skriv «k: …»").waitFor();
    assert.equal((await t.objects()).length, 0);
  });

  it("lager en parabel av et punkt og en likning skrevet rett inn", async () => {
    await t.type("Parabel((1,4), y = 2)");
    const [parabola] = await t.objects();
    assert.equal(parabola.kind, "conic");
    assert.equal(parabola.conic.subtype, "parabola");
    assert.match(parabola.text, /Parabel\(\(1, 4\), y = 2\)$/);
    assert.equal((await t.objects()).length, 1);
  });

  it("holder tangenten ved en x-verdi i takt med funksjonen", async () => {
    await typeAll("f(x) = x^2", "t = Tangent(2, f)");
    assert.match((await t.named("t")).decimalValue.text, /4\*?x - 4/);
    await t.type("f(x) = x^3");
    assert.match((await t.named("t")).decimalValue.text, /12\*?x - 16/);
  });

  it("skjærer en linje og en sirkel som er skrevet inne i kommandoen, og følger punktene", async () => {
    await typeAll("A = (-4, 0)", "B = (4, 0)", "C = (1, 0)", "Skjæring(Linje(A,B), Sirkel(C, 2))");
    const found = async () => (await points()).filter((p) => p.text.includes("Skjæring"));
    let xs = (await found()).map((p) => coordinates(p)[0]);
    assert.equal(xs.length, 2);
    near(xs[0], -1);
    near(xs[1], 3);
    assert.equal((await t.objects()).length, 5);

    await t.drag([1, 0], [-1, 0]);
    await t.until(async () => {
      xs = (await found()).map((p) => coordinates(p)[0]);
      return Math.abs(xs[0] + 3) < 0.05 && Math.abs(xs[1] - 1) < 0.05;
    }, "at skjæringspunktene følger sentrum");
  });

  it("sier hva en kommando venter når argumentet har feil type", async () => {
    await t.type("a = 3");
    const field = t.page.getByRole("combobox", { name: "Inntasting" });
    await field.fill("Skjæring(a, y = x)");
    await field.press("Enter");
    await t.page
      .getByRole("alert")
      .getByText("«Skjæring» forventer to objekter som kan skjære hverandre, fikk «a», som er et tall.")
      .waitFor();
  });

  it("beholder navn og skrevne argumenter gjennom lagring og åpning", async () => {
    await typeAll("k: x^2/16 + y^2/4 = 1", "Skjæring(k, y = x/2 + 1)", "u: x^2 + y^2 < 1");
    const before = (await t.objects()).map((o) => [o.name, o.kind, o.text]);
    await t.rpc("test_set_dialog_path", { name: "navn.skcas" });
    await t.rpc("save", { saveAs: true });
    await t.rpc("new_document", {});
    assert.equal((await t.objects()).length, 0);
    await t.rpc("open", {});
    assert.deepEqual((await t.objects()).map((o) => [o.name, o.kind, o.text]), before);
  });
});
