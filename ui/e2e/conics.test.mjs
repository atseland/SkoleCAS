// Kjeglesnitt og 3D-forbedringene: likninger og kommandoer, tegningen, skjæringer, verktøy,
// likningsformene, lagret kamera, nøstede romkommandoer og bilde av 3D-visningen.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { coordinates, GL, start, VIEWPORT } from "./harness.mjs";

let t;

describe("Kjeglesnitt og 3D", () => {
  before(async () => (t = await start({ args: GL })), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  /** Polylinjene motoren tegner for objektet. */
  const lines = async (name) => {
    const { id } = await t.named(name);
    const { items } = await t.rpc("draw_list", { view: "graphics", viewport: VIEWPORT });
    return items.filter((i) => i.type === "polyline" && i.object === id).map((i) => i.points);
  };
  /** Avstanden fra et punkt til polylinjene. */
  const distance = (polylines, [x, y]) => {
    let best = Infinity;
    for (const points of polylines) {
      for (let i = 1; i < points.length; i++) {
        const [[ax, ay], [bx, by]] = [points[i - 1], points[i]];
        const [dx, dy] = [bx - ax, by - ay];
        const length = dx * dx + dy * dy;
        const s = length ? Math.min(1, Math.max(0, ((x - ax) * dx + (y - ay) * dy) / length)) : 0;
        best = Math.min(best, Math.hypot(ax + s * dx - x, ay + s * dy - y));
      }
    }
    return best;
  };
  const only = async (kind) => {
    const found = (await t.objects()).filter((o) => o.kind === kind);
    assert.equal(found.length, 1, kind);
    return found[0];
  };

  it("tegner en ellipse fra likningen som en lukket kurve", async () => {
    await t.type("x^2/9 + y^2/4 = 1");
    const ellipse = await only("conic");
    assert.deepEqual(ellipse.conic, { subtype: "ellipse", general: false });

    const [said] = await t.rpc("a11y_describe", { ids: [ellipse.id], language: "nb" });
    assert.match(said, /^Ellipsen .* med sentrum \(0, 0\) og halvakser 3 og 2; likning/);
  });

  it("viser den generelle formen fra menyen på CAS-raden", async () => {
    await t.type("x^2/9 + y^2/4 = 1");
    await t.casMenuItem(1, "Vis generell form");
    await t.until(async () => (await only("conic")).conic.general, "generell form");
    await t.until(async () => (await t.casLine(1).innerText()).includes("36"), "likningen i raden");
  });

  it("holder ellipsen gjennom punktet mens et brennpunkt dras", async () => {
    await t.typeAll("F = (-2, 0)", "G = (2, 0)", "P = (0, 2)", "k = Ellipse(F, G, P)");
    assert.equal((await t.named("k")).conic.subtype, "ellipse");
    assert.ok(distance(await lines("k"), [0, 2]) < 0.01);
    const before = (await t.named("k")).decimalValue.text;
    await t.drag([-2, 0], [-3, -1]);
    await t.until(async () => (await t.named("k")).decimalValue.text !== before, "ny likning");
    const [fx, fy] = coordinates(await t.named("F"));
    assert.ok(Math.hypot(fx + 3, fy + 1) < 0.1, `F = (${fx}, ${fy})`);
    assert.ok(distance(await lines("k"), [0, 2]) < 0.01, "gjennom P");
    // Summen av avstandene til brennpunktene er den samme overalt på kurven.
    const sum = ([x, y]) => Math.hypot(x - fx, y - fy) + Math.hypot(x - 2, y);
    for (const p of (await lines("k"))[0]) assert.ok(Math.abs(sum(p) - sum([0, 2])) < 1e-6);
  });

  it("lager kjeglesnittet gjennom fem punkter, også med verktøyet", async () => {
    await t.show("Verktøy");
    await t.tool("Ellipse");
    for (const at of [
      [-2, 0],
      [2, 0],
      [0, 2],
    ])
      await t.click(...at);
    const made = await t.until(
      async () => (await t.objects()).find((o) => o.kind === "conic"),
      "ellipsen",
    );
    assert.equal(made.conic.subtype, "ellipse");
    await t.tool("Kjeglesnitt gjennom fem punkter");
    for (const at of [
      [-5, -3],
      [-4, -2],
      [-2, -3],
      [-3, -4],
      [-5, -4],
    ])
      await t.click(...at);
    await t.until(
      async () => (await t.objects()).filter((o) => o.kind === "conic").length === 2,
      "kjeglesnittet",
    );
  });

  const space = () => t.page.locator(".space");
  const openSpace = async () => {
    await t.app("3D");
    await t.page.locator(".space[data-quality]").waitFor();
    // 3D har CAS-loggen ved siden av rommet; testene skriver i den.
    await t.show("CAS");
  };
  const camera = async () =>
    Promise.all(
      ["azimuth", "elevation", "half"].map((n) => space().getAttribute(`data-${n}`).then(Number)),
    );

  it("lagrer kameraet i 3D med dokumentet", async () => {
    await openSpace();
    const home = await camera();
    await t.type("P = (1, 2, 3)");
    const canvas = t.page.locator(".space canvas");
    await canvas.focus();
    for (const key of ["ArrowLeft", "ArrowLeft", "ArrowLeft", "ArrowUp", "-"]) {
      await t.page.keyboard.press(key);
    }
    const turned = await t.until(async () => {
      const now = await camera();
      return now.every((v, i) => v !== home[i]) && now;
    }, "at kameraet snur");
    await t.rpc("test_set_dialog_path", { name: "kamera.skcas" });
    await t.page.keyboard.press("Control+s");
    await t.until(async () => (await t.page.title()) === "kamera – SkoleCAS", "lagringen");
    const saved = (await t.rpc("view_state")).camera;
    assert.ok(
      Math.abs(saved.azimuth - turned[0]) < 1e-3 && Math.abs(saved.half - turned[2]) < 1e-3,
    );

    await t.menu("Ny");
    await openSpace();
    await t.until(async () => String(await camera()) === String(home), "utgangskameraet");

    await t.page.keyboard.press("Control+o");
    await t.until(async () => (await t.objects()).length === 1, "åpningen");
    await t.until(async () => String(await camera()) === String(turned), "det lagrede kameraet");
  });

  it("regner ut nøstede kommandoer og vektorer i rommet", async () => {
    await openSpace();
    await t.typeAll(
      "A = (0, 0, 1)",
      "B = (1, 0, 1)",
      "C = (0, 1, 1)",
      "D = (2, 3, 0)",
      "E = (2, 3, 4)",
    );
    await t.type("S = Skjæring(Plan(A, B, C), Linje(D, E))");
    await t.type("u = Vektor(1, 2, 3)");

    // Et skrevet punkt kan gjøres om til vektor og tilbake fra menyen på CAS-raden, og raden
    // skrives om til den nye formen.
    await t.type("Q = (1, 1, 1)");
    const row = (await t.casRows()).findIndex((r) => r.defines === "Q") + 1;
    assert.ok(row > 0, "raden til Q");
    await t.casMenuItem(row, "Gjør om til vektor");
    await t.until(async () => (await t.named("Q")).kind === "vector3", "vektoren");
    assert.equal((await t.named("Q")).text, "Q = Vektor(1, 1, 1)");
    assert.match((await t.casRows())[row - 1].input, /Vektor\(1, 1, 1\)/);
    await t.casMenuItem(row, "Gjør om til punkt");
    await t.until(async () => (await t.named("Q")).kind === "point3", "punktet");

    // Objektlisten i 3D virker fortsatt, og har de nye objektene.
    const view = await t.rpc("a11y_view", {
      view: "graphics3d",
      viewport: VIEWPORT,
      language: "nb",
    });
    assert.ok(view.objects.some((o) => o.name === "S" && o.position?.length === 3));
    assert.ok(view.objects.some((o) => o.name === "u"));
  });

  /** Andelen piksler som er tegnet på, og gjennomsiktigheten i et hjørne. */
  const inspect = (png) =>
    t.page.evaluate(async (data) => {
      const image = new Image();
      image.src = `data:image/png;base64,${data}`;
      await image.decode();
      const canvas = document.createElement("canvas");
      [canvas.width, canvas.height] = [image.width, image.height];
      const paint = canvas.getContext("2d");
      paint.drawImage(image, 0, 0);
      const { data: pixels } = paint.getImageData(0, 0, image.width, image.height);
      let inked = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        const white = pixels[i] > 250 && pixels[i + 1] > 250 && pixels[i + 2] > 250;
        if (pixels[i + 3] > 0 && !white) inked++;
      }
      return { width: image.width, corner: pixels[3], inked: inked / (pixels.length / 4) };
    }, png.toString("base64"));

  it("eksporterer og skriver ut 3D-visningen", async () => {
    await openSpace();
    await t.type("k = Kule((0, 0, 0), 3)");
    await t.menu("Eksporter …");
    const box = t.page.getByRole("dialog", { name: "Eksporter" });
    const choice = box.getByRole("combobox", { name: "Visning", exact: true });
    // Bare 3D er fremme, så det er foreslått.
    assert.equal(await choice.locator("option:checked").innerText(), "3D-grafikk");
    assert.equal(await box.getByRole("button", { name: "Lagre SVG …" }).count(), 0);
    const save = () => box.getByRole("button", { name: "Lagre PNG …" }).click();
    const solid = await inspect(await t.written("rom.png", save));
    assert.equal(solid.corner, 255);
    assert.ok(solid.inked > 0.05, `${solid.inked}`);
    await box.getByRole("checkbox", { name: "Gjennomsiktig bakgrunn" }).check();
    const clear = await inspect(await t.written("klar.png", save));
    assert.equal(clear.corner, 0);
    assert.ok(clear.inked > 0.05, `${clear.inked}`);
    await box.getByRole("button", { name: "Lukk" }).click();

    await t.menu("Skriv ut …");
    const print = t.page.getByRole("dialog", { name: "Utskrift" });
    await print.getByRole("img", { name: "3D-grafikk" }).waitFor();
    assert.equal(await print.getByRole("img", { name: "Grafikk", exact: true }).count(), 0);
    await t.page.keyboard.press("Escape");
  });
});
