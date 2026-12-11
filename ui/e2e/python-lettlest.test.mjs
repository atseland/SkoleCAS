// Lettlest for Python-figurer: søyler, kake, to y-akser, logaritmisk akse og mange punkter tegnes på nytt
// (svg i stedet for bildet) og er samme figurtype som Python laget: antall søyler, biter og punkter og
// aksene stemmer med figuren.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { CASES } from "./lettlest-cases.mjs";
import { PYTHON_DEFAULTS, start } from "./python-harness.mjs";

let app;
before(async () => {
  app = await start();
  await app.fresh();
  await app.rpc("set_app_settings", {
    settings: {
      ...(await app.rpc("app_settings")),
      python: PYTHON_DEFAULTS,
      largeScreen: false,
      pythonFigures: "readable",
    },
  });
  await app.page.reload();
  await app.idle();
  await app.app("Python");
  await app.ready();
});
after(() => app?.stop());

const svg = () => app.page.locator(".python-figure svg[data-readable]");

/** Kjør koden og vent på Lettlest-figuren; bildet fra Python skal ikke vises. */
async function draw(code) {
  await app.setCode(code);
  await app.run();
  await app.finished();
  await svg().waitFor();
  assert.equal(
    await app.page.locator(".python-figure img").count(),
    0,
    "Lettlest faller ikke tilbake til originalen",
  );
  assert.equal(await app.page.locator(".python-figure .tilpasset").count(), 1);
}

const texts = () =>
  svg()
    .locator("text")
    .evaluateAll((ts) => ts.map((t) => t.textContent));

test("søylediagram: åtte søyler med kant, skravur på serie to, ingen verdier på søylene", async () => {
  await draw(CASES.bars);
  const bars = svg().locator("g[clip-path] > rect");
  assert.equal(await bars.count(), 8);
  const fills = await bars.evaluateAll((rs) => rs.map((r) => r.getAttribute("fill")));
  assert.equal(fills.filter((f) => f.startsWith("url(")).length, 4, "serie to har skravur");
  assert.equal(
    fills.filter((f) => !f.startsWith("url(")).length,
    4,
    "serie én har heltrukken farge",
  );
  assert.ok((await bars.first().getAttribute("stroke")) !== "none", "søylene har kant");
  assert.equal(await svg().locator("pattern").count(), 1);
  const all = await texts();
  for (const expected of ["Poeng per dag", "Poeng", "Man", "Klasse A", "Klasse B"])
    assert.ok(all.includes(expected), expected);
  assert.ok(
    !all.includes("8") || all.filter((t) => t === "8").length === 1,
    "verdien 8 står bare som aksetall",
  );
});

test("kakediagram: fire biter med mønster, navn og prosent der matplotlib satte dem", async () => {
  await draw(CASES.pie);
  const wedges = svg().locator("g[clip-path] > path");
  assert.equal(await wedges.count(), 4);
  const fills = await wedges.evaluateAll((ps) => ps.map((p) => p.getAttribute("fill")));
  assert.ok(
    fills.every((f) => f.startsWith("url(")),
    "hver bit har mønster",
  );
  assert.equal(new Set(fills).size, 4);
  const all = await texts();
  for (const expected of ["Fotball", "Håndball", "Ski", "Annet", "40%", "25%", "20%", "15%"])
    assert.ok(all.includes(expected), expected);
  // Navnene står i samme rekkefølge som matplotlib la dem (rekkefølgen i ax.texts).
  assert.deepEqual(
    all.filter((t) => ["Fotball", "Håndball", "Ski", "Annet"].includes(t)),
    ["Fotball", "Håndball", "Ski", "Annet"],
  );
});

test("to y-akser: én figur, hver akse i fargen til kurven sin, forklaringen inne i plottet", async () => {
  await draw(CASES.twin);
  assert.equal(await app.page.locator(".python-figure").count(), 1);
  const colors = await svg()
    .locator("text")
    .evaluateAll((ts) =>
      ts
        .filter((t) => ["Distanse (m)", "Fart (m/s)"].includes(t.textContent))
        .map((t) => [t.textContent, t.getAttribute("fill")]),
    );
  assert.deepEqual(colors, [
    ["Distanse (m)", "var(--py-lettlest-1)"],
    ["Fart (m/s)", "var(--py-lettlest-2-tekst)"],
  ]);
  // Én y-akse til venstre og én til høyre.
  const anchors = await svg()
    .locator("text")
    .evaluateAll((ts) =>
      ts
        .filter((t) => /^\d+(\.\d)?$/.test(t.textContent))
        .map((t) => t.getAttribute("text-anchor")),
    );
  assert.ok(anchors.includes("end") && anchors.includes("start"));
  const curves = svg().locator("g[clip-path] > path");
  assert.equal(await curves.count(), 2);
  const dashes = await curves.evaluateAll((ps) =>
    ps.map((p) => p.getAttribute("stroke-dasharray")),
  );
  assert.equal(dashes[0], null);
  assert.ok(dashes[1], "andre kurve er stiplet");
  // Ingen navn ved enden av kurvene: «Distanse» og «Fart» står bare i forklaringen.
  const all = await texts();
  assert.equal(all.filter((t) => t === "Distanse").length, 1);
  assert.equal(all.filter((t) => t === "Fart").length, 1);
  const box = await svg().locator("path[data-frame]").boundingBox();
  const legend = await svg().locator("rect[rx]").boundingBox();
  assert.ok(
    legend.x >= box.x && legend.x + legend.width <= box.x + box.width,
    "forklaringen står inne i plottet",
  );
  assert.ok(legend.y >= box.y && legend.y + legend.height <= box.y + box.height);
});

test("logaritmisk akse: 10-potenser og små merker mellom, samme akse", async () => {
  await draw(CASES.log);
  assert.equal(await svg().locator("text tspan[dy]").count(), 6, "10⁰ til 10⁵ med hevet eksponent");
  const all = await texts();
  assert.ok(all.includes("10") || all.some((t) => t.startsWith("10")));
  // Merkene: seks store og flere små (kortere) på y-aksen.
  const ticks = await svg().locator(":scope > path").first().getAttribute("d");
  const yTicks = [...ticks.matchAll(/h-(\d+(?:\.\d+)?)/g)].map((m) => Number(m[1]));
  assert.ok(yTicks.filter((v) => v < 5).length >= 20, "små merker mellom potensene");
  assert.equal(yTicks.filter((v) => v >= 5).length, 6);
});

test("mange punkter: alle punktene med matplotlibs gjennomsiktighet, med kant i fyllfargen", async () => {
  await draw(CASES.scatter);
  const points = svg().locator("g[clip-path] > path");
  assert.equal(
    await points.count(),
    5000,
    "hvert punkt er et eget element, så de legger seg oppå hverandre",
  );
  const style = await points
    .first()
    .evaluate((p) => [p.getAttribute("fill-opacity"), p.getAttribute("stroke")]);
  assert.deepEqual(style, ["0.4", "var(--py-lettlest-1)"], "kanten i fyllfargen, som matplotlib");
});

test("få punkter uten gjennomsiktighet: tynn hvit kant, alle punktene i én bane", async () => {
  await draw(CASES.scatterSmall);
  const path = svg().locator("g[clip-path] > path");
  assert.equal(await path.count(), 1);
  assert.equal(await path.getAttribute("stroke"), "var(--py-bakgrunn)");
  assert.equal(await path.getAttribute("fill-opacity"), null);
  assert.equal((await path.getAttribute("d")).split("M").length - 1, 4);
});

test("scatter med fargekart: vises som originalen, ikke tegnet på nytt", async () => {
  await app.setCode(CASES.colormap);
  await app.run();
  await app.finished();
  await app.page.locator(".python-figure img").waitFor();
  assert.equal(await app.page.locator(".python-figure svg[data-readable]").count(), 0);
});
