// Nullpunkter fra forslagsknappen og fra kommandoen: de gir det samme, også utenfor utsnittet,
// og et numerisk søk sier fra om at det er avgrenset.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("Søk på grafer", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(() => assert.deepEqual(t.errors, [], "feil i konsollen"));

  const suggest = async (name, button) => {
    await t.analyse(name, button);
    await t.idle();
  };
  const points = async () => (await t.objects()).filter((o) => o.kind === "point");
  /**
   * Grafikken står ved siden av CAS-loggen og er smalere enn den var ved siden av Utforsk; to
   * steg ut gir igjen et utsnitt med minst fem nullpunkter av sin(x).
   */
  const wider = async () => {
    for (let i = 0; i < 2; i++) {
      await t.page.getByRole("button", { name: "Zoom ut" }).first().click();
      await t.idle();
    }
  };

  it("finner alle nullpunktene til et polynom, også utenfor utsnittet", async () => {
    await t.type("f(x) = (x - 20)(x - 30)");
    await suggest("f", "Nullpunkter");
    await t.until(async () => (await points()).length === 2, "begge nullpunktene");
    const found = await points();
    assert.deepEqual(found.map((p) => p.decimalValue.text), ["(20, 0)", "(30, 0)"]);
    assert.deepEqual(found.map((p) => p.text), ["A = Nullpunkt(f, 1)", "B = Nullpunkt(f, 2)"]);
    assert.equal(await t.page.getByText(/numerisk søk/i).count(), 0);

    await suggest("f", "Nullpunkter");
    await t.page.getByText("Punktene finnes fra før.").waitFor();
    assert.equal((await points()).length, 2);
  });

  it("gir minst fem punkter fra en generell løsning, uten merknad om numerisk søk", async () => {
    await t.type("g(x) = sin(x)");
    await wider();
    await suggest("g", "Nullpunkter");
    await t.until(async () => (await points()).length >= 5, "nullpunktene i utsnittet");
    assert.equal(await t.page.getByText(/numerisk søk/i).count(), 0);
  });

  it("sier fra når søket er numerisk og avgrenset", async () => {
    await t.type("g(x) = sin(x) + x/1000");
    await wider();
    await suggest("g", "Nullpunkter");
    // Uten domene er det synlige utsnittet søkeområdet.
    await t.page.getByText(/Søkte numerisk fra x = -?[\d.]+ til x = [\d.]+/).waitFor();
    const count = (await points()).length;
    assert.ok(count >= 5 && count <= 13, `${count} nullpunkter`);
  });

  // CAS mangler: punktene fra en handling eies ikke av noen rad (0M), så ingen rad viser
  // merknaden om søket ved punktene. I Utforsk sto den under hvert punkt.
  it("viser merknaden om numerisk søk ved punktene etterpå", { todo: true }, async () => {
    await t.type("g(x) = sin(x) + x/1000");
    await wider();
    await suggest("g", "Nullpunkter");
    await t.page.getByText(/Funnet ved numerisk søk fra x = -?[\d.]+ til x = [\d.]+/).first().waitFor({ timeout: 5_000 });
  });

  it("følger utsnittet når grafen uten domene zoomes", async () => {
    await t.type("g(x) = sin(x)");
    await wider();
    // I CAS løses `Nullpunkt` i raden; øyet viser punktene i grafikken.
    await t.casShow(await t.casType("Nullpunkt(g)"));
    const first = async () => (await points())[0].decimalValue.text;
    const before = await first();
    assert.ok((await points()).length >= 5);
    await t.page.getByRole("button", { name: "Zoom ut" }).first().click();
    // Punktene har faste numre; det første følger den venstre kanten av utsnittet.
    await t.until(async () => (await first()) !== before, "nullpunktet flyttet seg med utsnittet");
  });

  it("tegner en delt forskrift bit for bit med ringer i endene", async () => {
    await t.type("f(x) := x^2 - 1, x < -1; 1 - x^2, -1 <= x < 1; x^2 - 1, x >= 1");
    await t.type("g(x) := 0, x < 1; 3, x >= 1");
    const lines = (name) =>
      t.drawn(name).then((items) => items.filter((i) => i.type === "polyline"));
    const f = await lines("f");
    assert.equal(f.length, 3, "tre biter, tre linjer");
    const xs = f.map((l) => [l.points[0][0], l.points[l.points.length - 1][0]]);
    assert.ok(xs[0][1] <= -1 + 1e-9 && xs[1][0] >= -1 - 1e-9 && xs[1][1] <= 1 + 1e-9, JSON.stringify(xs));
    // Sprang: to vannrette linjer, ingen loddrett strek mellom dem.
    const g = await lines("g");
    assert.equal(g.length, 2);
    for (const line of g) assert.ok(line.points.every((p) => p[1] === line.points[0][1]));
    // Ringene: fylt prikk der g har verdien (1, 3), åpen ring ved grensen nedenfra (1, 0).
    const items = await t.drawList();
    const at = (item, x, y) => Math.abs(item.pos[0] - x) < 1e-9 && Math.abs(item.pos[1] - y) < 1e-9;
    assert.ok(items.some((i) => i.type === "point" && at(i, 1, 3)), "fylt ring i (1, 3)");
    assert.ok(items.some((i) => i.type === "marker" && i.shape === "ring" && at(i, 1, 0)), "åpen ring i (1, 0)");
    // f er sammenhengende i -1 og 1: verken ring eller prikk.
    assert.ok(!items.some((i) => (i.type === "point" || i.type === "marker") && at(i, -1, 0)), "ingen markering i (-1, 0)");
    if (process.env.SHOTS) await t.page.screenshot({ path: process.env.SHOTS });
  });
});
