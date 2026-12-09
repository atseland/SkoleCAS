// Lister, regresjon fra algebralister, vektorregning og den entydige «Normal».
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { coordinates, near, start, VIEWPORT } from "./harness.mjs";

let t;


describe("Lister, regresjon og vektorer", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(() => assert.deepEqual(t.errors, [], "feil i konsollen"));

  const value = async (name) => (await t.named(name)).decimalValue?.text;

  it("tegner punktene i en følge", async () => {
    await t.type("L = Følge((k, k^2/4); -2 <= k <= 2)");
    assert.equal((await t.named("L")).kind, "list");
    const points = (await t.drawn("L")).filter((i) => i.type === "point");
    assert.deepEqual(
      points.map((p) => p.pos),
      [[-2, 1], [-1, 0.25], [0, 0], [1, 0.25], [2, 1]],
    );
    assert.equal((await t.objects()).length, 1);
  });

  it("holder regresjonslinjen i takt med punktene mens et av dem dras", async () => {
    await t.typeAll("A = (0, 0)", "B = (1, 1)", "C = (2, 2)", "D = (3, 3)");
    await t.typeAll("f = RegLin({A, B, C, D})", "r = Forklaringsgrad(f)");
    assert.equal((await t.named("f")).kind, "function");
    assert.equal(await value("r"), "1");

    // Minste kvadraters linje gjennom punktene slik de står nå.
    const expected = async () => {
      const points = [];
      for (const name of ["A", "B", "C", "D"]) points.push(coordinates(await t.named(name)));
      const mean = (i) => points.reduce((sum, p) => sum + p[i], 0) / points.length;
      const [mx, my] = [mean(0), mean(1)];
      const slope =
        points.reduce((s, [x, y]) => s + (x - mx) * (y - my), 0) /
        points.reduce((s, [x]) => s + (x - mx) ** 2, 0);
      return (x) => my + slope * (x - mx);
    };
    const follows = async () => {
      const line = await expected();
      const curve = (await t.drawn("f")).filter((i) => i.type === "polyline").flatMap((i) => i.points);
      return curve.length > 1 && curve.every(([x, y]) => Math.abs(y - line(x)) < 1e-6);
    };
    assert.ok(await follows());

    await t.page.mouse.move(...(await t.screen(3, 3)));
    await t.page.mouse.down();
    await t.page.mouse.move(...(await t.screen(3, 1)), { steps: 8 });
    // Også før punktet slippes.
    await t.until(async () => coordinates(await t.named("D"))[1] < 1.2 && follows(), "linjen under draingen");
    await t.page.mouse.up();
    assert.ok(await follows());
    near(coordinates(await t.named("D"))[1], 1, 0.1);
    assert.ok(Number(await value("r")) < 0.9);
  });

  it("lar punktene i en navngitt liste fortsatt dras", async () => {
    await t.typeAll("A = (0, 0)", "B = (1, 1)", "C = (2, 2)", "D = (3, 3)");
    await t.typeAll("l = {A, B, C, D}", "s = Sorter(l)", "f = RegLin(l)");
    // Listene tegner ikke punktene en gang til oppå dem som finnes.
    assert.deepEqual(await t.drawn("l"), []);
    assert.deepEqual(await t.drawn("s"), []);
    await t.drag([3, 3], [3, 1]);
    await t.until(async () => coordinates(await t.named("D"))[1] < 1.2, "at D flytter seg");
    const curve = (await t.drawn("f")).flatMap((i) => i.points ?? []);
    const [x, y] = curve[0];
    near(y, 0.4 * x + 0.4, 0.1 * (1 + Math.abs(x)));
    const view = await t.rpc("a11y_view", { view: "graphics", viewport: VIEWPORT, language: "nb" });
    assert.match(view.objects.find((o) => o.name === "f").description, /regresjon.*forklaringsgrad/);
  });

  it("regner skalarproduktet av vektorer og tegner dem som piler", async () => {
    await t.typeAll("A = (1, 2)", "u = Vektor(A, (3, 3))", "v = Vektor((1, 2))");
    await t.typeAll("s = Skalarprodukt(u, v)", "w = u + v", "p = ErVinkelrett(u, v)");
    assert.equal(await value("s"), "4");
    assert.equal((await t.named("w")).kind, "vector");
    assert.equal(await value("w"), "(3, 3)");
    const arrow = await t.drawn("w");
    assert.deepEqual(arrow.map((i) => i.type).sort(), ["polygon", "polyline"], "strek og pilspiss");
    assert.deepEqual(arrow.find((i) => i.type === "polyline").points, [[0, 0], [3, 3]]);

    assert.equal((await t.named("p")).boolean, false);
    const { id } = await t.named("p");
    const [said] = await t.rpc("a11y_describe", { ids: [id], language: "nb" });
    assert.match(said, /^Påstanden p: .* er usann$/);

    await t.drag([1, 2], [5, 2]);
    await t.until(async () => Math.abs(Number(await value("s")) - 0) < 0.2, "at skalarproduktet følger A");
    const described = (await t.rpc("a11y_view", { view: "graphics", viewport: VIEWPORT, language: "nb" }))
      .objects;
    assert.match(described.find((o) => o.name === "w").description, /^Vektor w er lik/);
  });

  // venter på svar fra orkestratoren: CAS-raden viser «p = 0», ikke «usann» som objektet har.
  it("skriver en usann påstand som «usann» i raden", { todo: "CAS viser p = 0" }, async () => {
    await t.typeAll("u = Vektor((2, 1))", "v = Vektor((1, 2))", "p = ErVinkelrett(u, v)");
    await (await t.casRowFor("p = ErVinkelrett(u, v)")).getByText("usann").first().waitFor();
  });

  it("filtrerer en liste og regner på resultatet", async () => {
    await t.typeAll("l = {1, 5, 2, 8}", "h = Filtrer(l, x > 3)", "n = Antall(h)", "m = Snitt(h)");
    assert.equal(await value("h"), "{5, 8}");
    assert.equal(await value("n"), "2");
    assert.equal(await value("m"), "6.5");
    // I CAS eier rad 1 listen; den endres der.
    await t.casEnter(1, "l = {4, 4, 9}");
    await t.until(async () => (await value("h")) === "{4, 4, 9}", "at filteret følger listen");
    const view = await t.rpc("a11y_view", { view: "graphics", viewport: VIEWPORT, language: "nb" });
    assert.match(view.objects.find((o) => o.name === "h").description, /^Listen h, 3 ledd: 4; 4; 9/);
  });

  it("tolker Normal etter argumentene", async () => {
    await t.typeAll("A = (0, 0)", "B = (4, 2)", "g = Linje(A, B)", "C = (1, 3)");
    await t.type("h = Normal(g, C)");
    assert.equal((await t.named("h")).text, "h = Vinkelrett(g, C)");
    assert.equal((await t.named("h")).kind, "line");
    await t.type("p = Normal(0, 1, 0)");
    assert.equal(await value("p"), "0.5");
    await t.type("q = Normalfordeling(0, 1, 0)");
    assert.equal(await value("q"), "0.5");
    const help = await t.rpc("help_command", { name: "Normal", language: "nb" });
    assert.deepEqual(help.map((h) => h.id).sort(), ["Normalfordeling", "Vinkelrett"]);
  });

  // venter på svar fra orkestratoren: CAS-raden gir ikke forklaringen med begge formene.
  it("forklarer begge formene når Normal får feil argumenter", { todo: "CAS mangler feilen" }, async () => {
    const field = t.field();
    await field.fill("Normal(1, 2)");
    await field.press("Enter");
    await t.inputError().and(t.page.getByText(/Normalfordeling\(μ, σ, x\)/)).waitFor();
  });
});
