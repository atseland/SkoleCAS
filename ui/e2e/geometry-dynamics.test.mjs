// Dynamisk geometri: geometriske steder, spor, konstruksjonsforklaringen, dynamisk farge, de nye
// verktøyene og navngitte perspektiver. Alt går til en hodeløs side mot den ekte motoren.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { CLICK_ERROR, start } from "./harness.mjs";

const AXE = createRequire(import.meta.url).resolve("axe-core/axe.min.js");
let t;

describe("Dynamisk geometri", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const dots = async () =>
    (await t.drawList()).filter((i) => i.type === "dots").reduce((n, i) => n + i.points.length, 0);
  const rowMenu = async (name, item) => {
    const { text } = await t.named(name);
    await t.page.getByRole("button", { name: `Meny for ${text}` }).click();
    await t.page.getByRole("menuitem", { name: item, exact: true }).click();
  };
  const utf8 = async (name, action) => (await t.written(name, action)).toString("utf8");
  const violations = async () => {
    await t.idle();
    if (!(await t.page.evaluate(() => "axe" in window))) await t.page.addScriptTag({ path: AXE });
    return t.page.evaluate(async () => {
      const result = await window.axe.run(document, {
        runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] },
      });
      return result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
    });
  };

  /** Alle punktene i polylinjene til et geometrisk sted. */
  const trace = async (name) =>
    (await t.drawn(name)).filter((i) => i.type === "polyline").flatMap((i) => i.points);
  const assertCircle = (points, [cx, cy], radius) => {
    assert.ok(points.length > 60, `${points.length} punkter`);
    for (const [x, y] of points) assert.ok(Math.abs(Math.hypot(x - cx, y - cy) - radius) < 1e-6, `(${x}, ${y})`);
    const angles = points.map(([x, y]) => Math.atan2(y - cy, x - cx)).sort((a, b) => a - b);
    const gaps = angles.slice(1).map((a, i) => a - angles[i]);
    assert.ok(Math.max(...gaps) < 0.2, "kurven har hull");
  };

  it("tegner stedet til midtpunktet som en sirkel, og den følger når punktet dras", async () => {
    await t.typeAll("O = (0, 0)", "c = Sirkel(O, 2)", "A = PunktPå(c, 1.5708)", "B = (4, 0)", "M = Midtpunkt(A, B)");
    await t.type("s = GeometriskSted(M, A)");
    assertCircle(await trace("s"), [2, 0], 1);
    await t.drag([4, 0], [4, 2]);
    await t.until(async () => !(await t.named("s")).pending, "den fine kurven etter slippet");
    assertCircle(await trace("s"), [2, 1], 1);
    // Å dra driveren flytter ikke kurven.
    const before = await trace("s");
    await t.drag([0, 2], [2, 0]);
    assert.deepEqual(await trace("s"), before);
    assert.match((await t.rpc("a11y_describe", { ids: [(await t.named("s")).id], language: "nb" }))[0], /banen til M/);
  });

  it("lager et geometrisk sted med verktøyet", async () => {
    await t.typeAll("O = (0, 0)", "c = Sirkel(O, 2)", "A = PunktPå(c, 1.5708)", "B = (4, 0)", "M = Midtpunkt(A, B)");
    await t.app("Geometri");
    await t.tool("Geometrisk sted");
    await t.click(2, 1);
    await t.click(0, 2);
    const made = await t.until(async () => (await t.objects()).find((o) => o.kind === "locus"), "stedet");
    assert.equal(made.text.replace(/^.*= /, ""), "GeometriskSted(M, A)");
  });

  it("samler opp sporet mens et punkt dras, og tømmer det", async () => {
    await t.typeAll("A = (0, 0)");
    await rowMenu("A", "Slå på spor");
    await t.until(async () => (await t.named("A")).trace, "sporet slått på");
    // Sporet får ett merke for hvert sted motoren får.
    await t.drag([0, 0], [3, 1], { every: true });
    const found = await t.until(async () => (await dots()) > 3 && dots(), "prikkene");
    await t.drag([3, 1], [1, 2], { every: true });
    await t.until(async () => (await dots()) > found, "flere prikker");
    // Sporet lagres ikke uten at det er valgt.
    await utf8("uten.skcas", () => t.rpc("save", { saveAs: true }));
    const keep = t.page.getByRole("checkbox", { name: "Behold i fila" });
    assert.equal(await keep.isChecked(), false);
    assert.deepEqual(await violations(), []);
    await t.page.getByRole("button", { name: "Tøm spor" }).click();
    await t.until(async () => (await dots()) === 0, "tomt spor");
    await t.page.getByRole("button", { name: "Tøm spor" }).waitFor({ state: "detached" });
    await rowMenu("A", "Slå av spor");
    await t.until(async () => !(await t.named("A")).trace, "sporet slått av");
  });

  it("forklarer konstruksjonen i rekkefølge og spiller den av", async () => {
    await t.typeAll("A = (-2, 0)", "B = (2, 0)", "M = Midtpunkt(A, B)", "g = Linje(A, B)");
    await t.page.getByRole("navigation", { name: "Paneler" }).getByRole("button", { name: "Forklaring" }).click();
    const panel = t.page.getByRole("region", { name: "Forklaring", exact: true });
    const rows = panel.locator("tbody tr");
    await t.until(async () => (await rows.count()) === 4, "fire steg");
    assert.deepEqual(await panel.locator("tbody th").allInnerTexts().then((n) => n.map((s) => s.trim())), ["A", "B", "M", "g"]);
    const shown = async () => new Set((await t.drawList()).map((i) => i.object).filter((id) => id != null));
    assert.equal((await shown()).size, 4);
    await panel.getByRole("button", { name: /til og med steg 2/ }).click();
    await t.until(async () => (await shown()).size === 2, "bare to objekter");
    await panel.getByRole("button", { name: "Neste steg" }).click();
    await t.until(async () => (await shown()).size === 3, "tre objekter");
    // Tastaturet går gjennom stegene fra tabellen.
    await panel.getByRole("button", { name: /til og med steg 3/ }).focus();
    await t.page.keyboard.press("ArrowUp");
    await t.until(async () => (await shown()).size === 2, "tilbake med pil opp");
    await t.page.keyboard.press("End");
    await t.until(async () => (await shown()).size === 4, "alt med End");
    // Med bare stoppunkter hopper «forrige» dit.
    await panel.getByRole("checkbox", { name: "Stoppunkt ved A" }).check();
    await panel.getByRole("checkbox", { name: "Bare stoppunkter" }).check();
    await panel.getByRole("button", { name: "Forrige steg" }).click();
    await t.until(async () => (await shown()).size === 1, "til stoppunktet");
    assert.deepEqual(await violations(), []);
    const markdown = await utf8("forklaring.md", () =>
      panel.getByRole("button", { name: "Lagre Markdown …" }).click(),
    );
    assert.match(markdown, /\| 3 \| M \| M = Midtpunkt\(A, B\) \| ≈ \(0, 0\) \|/);
    // Utskriften dekker appen: resten er ute av rekkefølgen, og fokus gis tilbake etterpå.
    const covered = () => t.page.evaluate(() => document.querySelectorAll(".app > [inert]").length);
    const printButton = panel.getByRole("button", { name: "Skriv ut forklaringen" });
    // Åpnet fra tastaturet: WebKit gir ikke knapper fokus ved klikk.
    await printButton.focus();
    await t.page.keyboard.press("Enter");
    const print = t.dialog("Skriv ut forklaringen");
    await print.waitFor();
    assert.ok((await covered()) >= 3);
    assert.equal(await t.page.evaluate(() => document.activeElement.closest(".print-view") !== null), true);
    await t.page.keyboard.press("Escape");
    await t.closed(print);
    assert.equal(await covered(), 0);
    assert.equal(await printButton.evaluate((e) => e === document.activeElement), true);
    // Lukkes panelet, vises alt igjen.
    await t.page.getByRole("navigation", { name: "Paneler" }).getByRole("button", { name: "Forklaring" }).click();
    await t.until(async () => (await shown()).size === 4, "alt etter lukking");
  });

  it("lar fargen følge en glider", async () => {
    await t.typeAll("a = 0", "P = (1, 1)", "Farge(P, a/5, 0, 1 - a/5)");
    const colour = async () => (await t.drawn("P")).find((i) => i.type === "point").style.color;
    assert.equal(await colour(), "#0000ff");
    const slider = t.page.getByRole("slider", { name: /\ba\b/ }).first();
    await slider.focus();
    await t.page.keyboard.press("End");
    await t.until(async () => (await colour()) === "#ff0000", "rød");
    await t.until(async () => (await t.named("P")).color === "#ff0000", "rødt i algebrafeltet");
    // Kommandoene endrer objektet og kan angres.
    await t.type("Skjul(P)");
    assert.equal((await t.drawn("P")).length, 0);
    await t.rpc("undo");
    assert.ok((await t.drawn("P")).length > 0);
    // Fargen kan redigeres i egenskapsdialogen.
    await t.reload();
    await t.page.getByRole("combobox", { name: "Inntasting" }).waitFor();
    await rowMenu("P", "Egenskaper …");
    const box = t.page.getByRole("dialog", { name: /^Egenskaper/ });
    await box.getByRole("tab", { name: "Farge" }).click();
    assert.equal(await box.getByRole("textbox", { name: "Rødt (0–1)" }).inputValue(), "a/5");
    assert.deepEqual(await violations(), []);
    await box.getByRole("combobox", { name: "Fargen regnes ut av" }).selectOption({ label: "Fargetone" });
    await box.getByRole("textbox", { name: "Fargetone (0–1)" }).fill("a/10");
    await box.getByRole("button", { name: "Bruk", exact: true }).click();
    await t.until(async () => !["#ff0000", "#0000ff"].includes(await colour()), "fargetonen");
  });

  it("lager en sektor, et tyngdepunkt og en tekst med verdi med verktøyene", async () => {
    await t.app("Geometri");
    await t.tool("Sektor");
    await t.click(0, 0);
    await t.click(2, 0);
    await t.click(0, 2);
    const sector = await t.until(async () => (await t.objects()).find((o) => o.kind === "sector"), "sektoren");
    assert.equal(sector.decimalValue.text, "3.141592654");
    const [fill] = (await t.drawn(sector.name)).filter((i) => i.type === "polygon");
    const [[cx, cy], ...arc] = fill.points;
    assert.ok(Math.hypot(cx, cy) < CLICK_ERROR, `sentrum (${cx}, ${cy})`);
    for (const [x, y] of arc) assert.ok(Math.abs(Math.hypot(x - cx, y - cy) - 2) < 1e-9);

    await t.tool("Tyngdepunkt");
    await t.click(0, 0);
    await t.click(2, 0);
    await t.click(0, 2);
    await t.until(async () => (await t.objects()).some((o) => o.text.includes("Tyngdepunkt(")), "tyngdepunktet");

    await t.tool("Tekst");
    await t.click(-3, 1);
    const box = t.page.getByRole("dialog", { name: "Tekst" });
    await box.getByRole("textbox", { name: "Tekst" }).fill(`Areal = %Areal(${sector.name})`);
    assert.deepEqual(await violations(), []);
    await box.getByRole("button", { name: "Bruk", exact: true }).click();
    await t.until(
      async () => (await t.drawList()).some((i) => i.type === "textBox" && i.plain === "Areal = 3.141592654"),
      "teksten med arealet",
    );
  });

  it("lagrer og bytter navngitte perspektiver, også gjennom filen", async () => {
    await t.page.getByRole("button", { name: "Perspektiver" }).click();
    const menu = t.page.getByRole("group", { name: "Lagrede perspektiver" });
    const panels = () => t.page.locator(".workspace > .panel").evaluateAll((all) => all.map((p) => p.classList[1]));
    await menu.getByRole("textbox", { name: "Navn på perspektivet" }).fill("Tegning");
    await menu.getByRole("button", { name: "Lagre perspektivet" }).click();
    await menu.getByRole("button", { name: "Tegning", exact: true }).waitFor();
    const saved = await panels();
    await t.page.getByRole("checkbox", { name: "CAS" }).check();
    await menu.getByRole("textbox", { name: "Navn på perspektivet" }).fill("Med CAS");
    await menu.getByRole("checkbox", { name: "For alle dokumenter" }).check();
    await menu.getByRole("button", { name: "Lagre perspektivet" }).click();
    await menu.getByRole("button", { name: /^Med CAS/ }).waitFor();
    await menu.getByRole("button", { name: "Tegning", exact: true }).click();
    await t.until(async () => (await panels()).join() === saved.join(), "det lagrede oppsettet");
    await menu.getByRole("button", { name: /^Med CAS/ }).click();
    await t.until(async () => (await panels()).includes("panel-cas"), "CAS-panelet");
    assert.deepEqual(await violations(), []);

    await utf8("visninger.skcas", () => t.rpc("save", { saveAs: true }));
    await t.rpc("new_document");
    assert.deepEqual((await t.rpc("perspectives")).document, []);
    assert.equal((await t.rpc("perspectives")).app.length, 1);
    await t.rpc("open", {});
    const found = await t.rpc("perspectives");
    assert.deepEqual(found.document.map((p) => p.name), ["Tegning"]);
    assert.deepEqual(found.document[0].layout.panels.map((p) => `panel-${p.id}`), saved);
    // Oppstarten henter det lagrede oppsettet; knappen leses først når det er på plass, ellers
    // kan klikket skru av perspektivene som nettopp kom fram.
    await t.reload();
    const toggle = t.page.getByRole("button", { name: "Perspektiver" });
    await toggle.waitFor();
    if ((await toggle.getAttribute("aria-pressed")) !== "true") await toggle.click();
    await menu.getByRole("button", { name: "Tegning", exact: true }).click();
    await t.until(async () => (await panels()).join() === saved.join(), "oppsettet fra filen");
    await menu.getByRole("button", { name: "Slett perspektivet Med CAS" }).click();
    await t.until(async () => (await t.rpc("perspectives")).app.length === 0, "slettet");
  });
});
