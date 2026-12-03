// Differensiallikninger og matriser: LøsODE i CAS, retningsfelt, numeriske løsningskurver og
// matriseobjekter i algebrafeltet.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

const VIEWPORT = { xmin: -8, xmax: 8, ymin: -6, ymax: 6, widthPx: 960, heightPx: 720 };

describe("Differensiallikninger og matriser", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(() => assert.deepEqual(t.errors, [], "feil i konsollen"));

  const drawn = async (name) => {
    const { id } = await t.named(name);
    const { items } = await t.rpc("draw_list", { view: "graphics", viewport: VIEWPORT });
    return items.filter((i) => i.object === id && i.type === "polyline").map((i) => i.points);
  };

  it("løser en differensiallikning med startverdi i CAS", async () => {
    await t.app("CAS");
    const field = t.page.getByRole("combobox", { name: "CAS-inntasting for rad 1" });
    await field.fill("LøsODE(y' = 2y, y(0) = 3)");
    await field.press("Enter");
    await t.until(
      async () => (await t.rpc("cas_rows"))[0]?.output?.text === "y = 3*e^(2*x)",
      "løsningen",
    );
    await t.page.locator(".cas-row").first().locator("output .katex").first().waitFor();
  });

  it("tegner retningsfeltet", async () => {
    await t.type("F = Retningsfelt(y' = x - y)");
    assert.equal((await t.named("F")).kind, "curve");
    const strokes = await drawn("F");
    assert.ok(strokes.length > 200, `${strokes.length} streker`);
    for (const [a, b] of strokes) {
      const [x, y] = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
      const slope = (b[1] - a[1]) / (b[0] - a[0]);
      assert.ok(Math.abs(slope - (x - y)) < 1e-6 * (1 + Math.abs(x - y)), `(${x}, ${y})`);
    }
  });

  it("oppdaterer den numeriske løsningen når glideren endres", async () => {
    await t.type("p = NLøsODE(y' = a y, 0, 1, 2)");
    const end = async () => (await drawn("p"))[0].at(-1);
    const near = ([x, y], k) => Math.abs(x - 2) < 1e-9 && Math.abs(y - Math.exp(2 * k)) < 1e-5;
    assert.ok(near(await end(), 1), `${await end()}`);
    await t.page.getByRole("slider", { name: "Glider a" }).fill("-1");
    await t.until(async () => near(await end(), -1), "at kurven følger glideren");
  });

  it("bruker en matrise som objekt", async () => {
    await t.type("A = [[1, 2], [3, 4]]");
    assert.equal((await t.named("A")).kind, "matrix");
    await t.type("d = Determinant(A)");
    assert.equal((await t.named("d")).decimalValue.text, "-2");
    await t.type("B = A^(-1)");
    assert.equal((await t.named("B")).decimalValue.text, "[[-2, 1], [1.5, -0.5]]");
    const row = t.page.locator('[data-row][aria-label^="Objekt A "]');
    await row.locator(".katex").first().waitFor();
    assert.match(await row.locator(".katex").first().textContent(), /1/);
  });
});
