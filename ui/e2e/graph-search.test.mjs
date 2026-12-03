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
    const row = t.page.getByRole("listitem", { name: new RegExp(`Objekt ${name}\\(x\\)`) });
    await row.click({ position: { x: 5, y: 5 } });
    await row.getByRole("button", { name: button }).click();
    await t.idle();
  };
  const points = async () => (await t.objects()).filter((o) => o.kind === "point");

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

  it("sier fra når søket er numerisk og avgrenset", async () => {
    await t.type("g(x) = sin(x)");
    await suggest("g", "Nullpunkter");
    await t.page.getByText("Søkte numerisk fra x = -20 til x = 20").waitFor();
    assert.equal((await points()).length, 13);
    // Merknaden står også ved punktene etterpå.
    await t.page.getByText("Funnet ved numerisk søk fra x = -20 til x = 20").first().waitFor();
  });

  it("gir det samme når kommandoen skrives", async () => {
    await t.type("f(x) = (x - 20)(x - 30)");
    await t.type("Nullpunkt(f)");
    assert.deepEqual((await points()).map((p) => p.decimalValue.text), ["(20, 0)", "(30, 0)"]);
  });
});
