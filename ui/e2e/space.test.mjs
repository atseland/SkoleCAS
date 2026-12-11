import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { coordinates, GL, start } from "./harness.mjs";

let t;

describe("3D", () => {
  before(async () => (t = await start({ args: GL })), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(async () => {
    await t.reset();
    await t.app("3D");
    await t.page.locator(".space[data-quality]").waitFor();
    // 3D har CAS-loggen ved siden av rommet; testene skriver i den.
    await t.show("CAS");
  });
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  /** Velg et verktøy (3D: via «Verktøy»-vinduet i kortet). */
  const pick = async (name) => {
    await t.tool(name);
  };
  const space = () => t.page.locator(".space");
  const canvas = () => t.page.locator(".space canvas");
  const attribute = async (name) => Number(await space().getAttribute(`data-${name}`));

  const BOX = { min: [-5, -5, -5], max: [5, 5, 5] };
  const scene = (quality = "fine") => t.rpc("scene3", { view: BOX, quality });
  const floats = (text) => [
    ...new Float32Array(new Uint8Array(Buffer.from(text, "base64")).buffer),
  ];
  const vertices = (mesh) => {
    const all = floats(mesh.positions);
    return Array.from({ length: all.length / 3 }, (_, i) => all.slice(3 * i, 3 * i + 3));
  };
  const meshOf = async (name, quality) => {
    const { id } = await t.named(name);
    return (await scene(quality)).items.find((i) => i.type === "mesh" && i.object === id);
  };
  const only = async (kind) => {
    const found = (await t.objects()).filter((o) => o.kind === kind);
    assert.equal(found.length, 1, kind);
    return found[0];
  };

  /** Vent til visningen har tegnet scenen i full oppløsning med så mange nett. */
  const drawn = (meshes) =>
    t.until(
      async () =>
        (await space().getAttribute("data-quality")) === "fine" &&
        (await attribute("meshes")) === meshes,
      `${meshes} nett i visningen`,
    );

  const view = async (name) => {
    await t.idle();
    await t.page
      .getByRole("group", { name: "Visninger" })
      .getByRole("button", { name, exact: true })
      .click();
    await t.idle();
  };

  /**
   * Klikk i visningen. Treffsøket går mot den tegnede scenen, så forrige klikk må være tegnet.
   */
  async function tap(at) {
    await t.idle();
    await t.page.mouse.click(...at);
    await t.idle();
  }

  /** Skjermpunktet til `(x, y, 0)` sett ovenfra med utgangsboksen. */
  async function ground(x, y) {
    await t.idle();
    const area = await canvas().boundingBox();
    const aspect = area.width / area.height;
    const far = (5 * 6.6) / Math.min(1, aspect);
    const scale = area.height / 2 / (far * Math.tan(Math.PI / 12));
    return [area.x + area.width / 2 + x * scale, area.y + area.height / 2 - y * scale];
  }

  /** Skjermpunktet der visningen tegner et punkt. */
  async function marker(name) {
    await t.idle();
    const { id } = await t.named(name);
    const mark = t.page.locator(`.space-point[data-object="${id}"]`);
    await mark.waitFor();
    const [x, y] = await mark.evaluate((el) =>
      el.style.transform.match(/-?[\d.]+(?=px)/g).map(Number),
    );
    const area = await canvas().boundingBox();
    return [area.x + x, area.y + y];
  }

  async function drag(from, to, modifier) {
    await t.idle();
    await t.page.mouse.move(...from);
    await t.page.mouse.down();
    if (modifier) await t.page.keyboard.down(modifier);
    await t.page.mouse.move(...to, { steps: 8 });
    await t.page.mouse.up();
    if (modifier) await t.page.keyboard.up(modifier);
    await t.idle();
  }

  const at = async (name) => coordinates(await t.named(name));

  it("tegner z = x^2 + y^2 som et trekantnett", async () => {
    await t.type("z = x^2 + y^2");
    const surface = await only("surface");
    const mesh = await meshOf(surface.name);
    const points = vertices(mesh);
    assert.ok(points.length > 500, `${points.length} hjørner`);
    for (const [x, y, z] of points) {
      assert.ok(z <= 5 + 1e-3);
      assert.ok(Math.abs(z - (x * x + y * y)) < 0.05, `(${x}, ${y}, ${z})`);
    }
    assert.ok(floats(mesh.normals).length === points.length * 3 && mesh.indices && mesh.edges);
    // Grov oppløsning mens noe dras gir et mindre svar.
    const coarse = await meshOf(surface.name, "coarse");
    assert.ok(coarse.positions.length < mesh.positions.length / 2);
    await drawn(1);
  });

  it("lager en kule fra en kommando", async () => {
    await t.type("M = (1, 0, 0)");
    await t.type("k = Kule(M, 2)");
    assert.equal((await t.named("k")).kind, "sphere");
    assert.equal((await t.named("k")).decimalValue.text, "(x - 1)^2 + y^2 + z^2 = 4");
    for (const [x, y, z] of vertices(await meshOf("k"))) {
      assert.ok(Math.abs(Math.hypot(x - 1, y, z) - 2) < 1e-5);
    }
    await drawn(1);
  });

  it("lager et plan gjennom tre punkter med kommandoen og med verktøyet", async () => {
    await t.type("A = (1, 0, 0)");
    await t.type("B = (0, 2, 0)");
    await t.type("C = (0, 0, 3)");
    await t.type("p = Plan(A, B, C)");
    assert.equal((await t.named("p")).decimalValue.text, "6x + 3y + 2z = 6");
    for (const [x, y, z] of vertices(await meshOf("p"))) {
      assert.ok(Math.abs(6 * x + 3 * y + 2 * z - 6) < 1e-4);
    }
    await drawn(1);

    await t.rpc("new_document");
    await t.reload();
    await t.app("3D");
    await view("Ovenfra");
    await pick("Plan gjennom 3 punkter");
    await t.page.getByRole("status").getByText("Velg tre punkter.").waitFor();
    for (const at of [
      [-3, -2],
      [3, -2],
      [0, 3],
    ]) {
      await tap(await ground(...at));
    }
    await t.until(async () => (await t.objects()).length === 4, "planet");
    assert.deepEqual(
      (await t.objects()).map((o) => o.kind),
      ["point3", "point3", "point3", "plane"],
    );
    const [x, y, z] = await at("B");
    assert.ok(Math.abs(x - 3) < 0.1 && Math.abs(y + 2) < 0.1 && z === 0, `(${x}, ${y}, ${z})`);
    await drawn(1);
    // Verktøyet gir én CAS-rad som eleven ser, slik verktøyene i planet gjør; punktene hører til den.
    const plane = (await t.objects()).find((o) => o.kind === "plane");
    const rows = await t.casRows();
    assert.deepEqual(
      rows.map((r) => [r.defines, r.shown, !!r.error]),
      [[plane.name, true, false]],
      JSON.stringify(rows.map((r) => r.input)),
    );
    assert.match(rows[0].input, /Plan\(A, B, C\)/);
    await t.page.locator("#panel-cas .cas-row").first().waitFor();
  });

  it("lar en glider styre en flate", async () => {
    await t.typeWithSliders("z = a x^2");
    const surface = await only("surface");
    const top = async () => Math.max(...vertices(await meshOf(surface.name)).map((p) => p[2]));
    const low = async () => Math.min(...vertices(await meshOf(surface.name)).map((p) => p[2]));
    assert.ok((await top()) > 4.9);
    await drawn(1);
    const before = await attribute("revision");
    await t.page.getByRole("slider", { name: "Glider a" }).fill("-1");
    await t.until(async () => (await t.named("a")).slider.value === -1, "glideren");
    assert.ok((await top()) <= 1e-6 && (await low()) < -4.9);
    await t.until(async () => (await attribute("revision")) > before, "ny scene i visningen");
    await drawn(1);
  });

  it("styres med knapper og tastatur", async () => {
    const [azimuth, elevation, half] = [
      await attribute("azimuth"),
      await attribute("elevation"),
      await attribute("half"),
    ];
    await canvas().focus();
    await t.page.keyboard.press("ArrowLeft");
    await t.page.keyboard.press("ArrowUp");
    await t.page.keyboard.press("+");
    assert.ok((await attribute("azimuth")) < azimuth);
    assert.ok((await attribute("elevation")) > elevation);
    assert.ok((await attribute("half")) < half);
    await view("Forfra");
    assert.equal(await attribute("elevation"), 0);
    await t.press(t.page.getByRole("button", { name: "Startvisning", exact: true }));
    assert.deepEqual(
      [await attribute("azimuth"), await attribute("elevation"), await attribute("half")],
      [azimuth, elevation, half],
    );
    // Dra bakgrunnen roterer; hjulet zoomer.
    const area = await canvas().boundingBox();
    const middle = [area.x + area.width / 2, area.y + area.height / 2];
    await drag(middle, [middle[0] + 100, middle[1]]);
    assert.ok((await attribute("azimuth")) < azimuth - 0.5);
    await t.page.mouse.wheel(0, -300);
    await t.until(async () => (await attribute("half")) < half, "zoom med hjulet");
    // Så lenge visningen roterer, blir grensesnittet aldri ledig: oppsummeringen utsettes for hvert
    // bilde. Rotasjonen startes, følges og stoppes derfor uten å vente på det.
    const spin = t.page.getByRole("button", { name: "Roter", exact: true });
    await t.idle();
    const spinning = await attribute("azimuth");
    await spin.click();
    await t.page.waitForFunction(
      (from) => Number(document.querySelector(".space").dataset.azimuth) > from + 0.1,
      spinning,
    );
    await spin.click();
    await t.press(t.page.getByRole("button", { name: "Startvisning", exact: true }));
  });

  it("drar punkter i xy-planet, i høyden med Skift, og med tastaturet", async () => {
    await t.type("P = (1, 1, 0)");
    await t.type("g = Linje(P, (0, 0, 1))");
    await view("Ovenfra");
    await drag(await marker("P"), await ground(-2, -1));
    await t.until(async () => (await at("P"))[0] < -1.5, "punktet flyttes");
    let [x, y, z] = await at("P");
    assert.ok(Math.abs(x + 2) < 0.1 && Math.abs(y + 1) < 0.1 && z === 0, `(${x}, ${y}, ${z})`);

    await view("Forfra");
    const from = await marker("P");
    await drag(from, [from[0], from[1] - 80], "Shift");
    await t.until(async () => (await at("P"))[2] > 1, "punktet løftes");
    const lifted = await at("P");
    assert.deepEqual(lifted.slice(0, 2), [x, y]);

    // Hele draingen angres i ett steg.
    await t.rpc("undo");
    assert.deepEqual(await at("P"), [x, y, 0]);
    await t.reload();
    await t.app("3D");
    await t.page.locator(".space-point[data-draggable]").waitFor();
    await t.idle();
    await canvas().focus();
    await t.page.keyboard.press("n");
    await t.page.keyboard.press("Shift+ArrowRight");
    await t.until(async () => (await at("P"))[0] > x, "tastaturflytting");
    await t.page.keyboard.press("PageUp");
    await t.until(async () => (await at("P"))[2] > 0, "tastaturløft");
  });

  it("bygger en pyramide med verktøyet og måler volumet", async () => {
    await view("Ovenfra");
    await pick("Pyramide");
    for (const at of [
      [-2, -2],
      [2, -2],
      [2, 2],
      [-2, 2],
      [-2, -2],
    ]) {
      await tap(await ground(...at));
    }
    const dialog = t.page.getByRole("dialog");
    await dialog.getByRole("textbox", { name: "Høyde" }).fill("3");
    await dialog.getByRole("button", { name: "Bruk" }).click();
    await t.until(async () => (await t.objects()).some((o) => o.kind === "solid"), "pyramiden");
    await drawn(1);
    await pick("Volum");
    await tap(await ground(0.5, 0.5));
    const number = await t.until(
      async () => (await t.objects()).find((o) => o.kind === "number"),
      "volumet",
    );
    assert.ok(Math.abs(Number(number.decimalValue.text) - 16) < 0.5, number.decimalValue.text);
    // Én rad for pyramiden og én for volumet.
    const solid = (await t.objects()).find((o) => o.kind === "solid");
    assert.deepEqual(
      (await t.casRows()).map((r) => r.defines),
      [solid.name, number.name],
    );
  });

  it("finner skjæringer, og lagrer og åpner 3D-objekter", async () => {
    for (const text of [
      "O = (0, 0, 0)",
      "g = Linje(O, (1, 1, 1))",
      "p = Plan((3, 0, 0), (0, 3, 0), (0, 0, 3))",
      "S = Skjæring(g, p)",
      "k = Kule(O, 3)",
      "c = Skjæring(p, k)",
      "f(x, y) = sin(x) cos(y)",
      "r(t) = (2cos(t), 2sin(t), t/4)",
    ]) {
      await t.type(text);
    }
    assert.equal((await t.named("S")).decimalValue.text, "(1, 1, 1)");
    assert.equal((await t.named("c")).kind, "circle3");
    const shape = async () => (await scene()).items.map((i) => [i.type, i.object]);
    const saved = [(await t.objects()).map((o) => [o.name, o.kind, o.text]), await shape()];
    await t.rpc("test_set_dialog_path", { name: "rom.skcas" });
    assert.equal((await t.rpc("save")).done, true);
    await t.rpc("new_document");
    assert.equal((await t.objects()).length, 0);
    assert.equal((await t.rpc("open")).done, true);
    // Et åpnet dokument starter på planet i motoren; grensesnittet velger flaten fra den lagrede fanen.
    await t.setSurface("space");
    assert.deepEqual(
      [(await t.objects()).map((o) => [o.name, o.kind, o.text]), await shape()],
      saved,
    );
  });

  it("virker med egenskapsdialogen og utskriften", async () => {
    await t.type("M = (1, 0, 0)");
    await t.type("k = Kule(M, 2)");
    const { id } = await t.named("k");
    // Egenskapene åpnes fra CAS-raden som eier kula, i dialogen som i planet.
    const row = (await t.casRows()).findIndex((r) => r.defines === "k") + 1;
    assert.ok(row > 0, "raden til k");
    const box = await t.casProperties(row);
    await t.page.keyboard.press("Escape");
    await box.waitFor({ state: "detached" });
    await t.page.getByRole("button", { name: "Arkiv" }).click();
    await t.page.getByRole("menuitem", { name: "Skriv ut …", exact: true }).click();
    const print = t.page.getByRole("dialog", { name: "Utskrift" });
    await print.waitFor();
    await t.page.keyboard.press("Escape");
    await print.waitFor({ state: "detached" });
    // Et skjult objekt forsvinner fra scenen.
    assert.ok((await scene()).items.some((i) => i.object === id));
    await t.rpc("update_object", { ids: [id], patch: { visible: false } });
    assert.ok(!(await scene()).items.some((i) => i.object === id));
  });

  it("tegner utskriftsbildet av 3D i det lyse temaet uansett tema", async () => {
    await t.type("A = (1, 2, 3)");
    await t.type("z = sin(x) + cos(y)");
    await drawn(1);
    const printed = async (colorScheme) => {
      await t.emulateMedia({ colorScheme });
      await t.menu("Skriv ut …");
      const picture = t.page.locator(".print-view img").first();
      await picture.waitFor();
      const found = await picture.getAttribute("src");
      await t.press(t.page.locator(".print-actions").getByRole("button", { name: "Lukk" }));
      await t.page.locator(".print-view").waitFor({ state: "detached" });
      return found;
    };
    const light = await printed("light");
    assert.match(light, /^data:image\/png/);
    assert.equal(await printed("dark"), light);
    // Temaet står som før: systemets, siste valgt til mørkt.
    assert.equal(await t.page.evaluate(() => document.documentElement.dataset.theme), "dark");
  });

  it("viser plane objekter i xy-planet og tegner noe synlig", async () => {
    // Rommet er egen flate: et punkt skrives med tre koordinater.
    await t.type("A = (1, 2, 0)");
    await t.type("f(x) = x^2 / 4");
    await t.type("z = sin(x) + cos(y)");
    const items = (await scene()).items;
    const point = items.find((i) => i.type === "point");
    assert.deepEqual(point.pos, [1, 2, 0]);
    const curve = items.find((i) => i.type === "polyline" && i.object === (point.object ?? 0) + 1);
    for (let i = 2, xs = floats(curve.points); i < xs.length; i += 3) assert.equal(xs[i], 0);
    await drawn(1);
    // Bare lerretet: tekstene over det skal ikke telle med.
    await t.page.addStyleTag({ content: ".space-overlay, .space .corner { display: none }" });
    const area = await canvas().boundingBox();
    const clip = {
      x: area.x + area.width / 4,
      y: area.y + area.height / 4,
      width: area.width / 2,
      height: area.height / 2,
    };
    const image = (await t.page.screenshot({ clip })).toString("base64");
    const colors = await t.page.evaluate(async (data) => {
      const picture = new Image();
      picture.src = `data:image/png;base64,${data}`;
      await picture.decode();
      const surface = document.createElement("canvas");
      [surface.width, surface.height] = [picture.width, picture.height];
      const ctx = surface.getContext("2d");
      ctx.drawImage(picture, 0, 0);
      const pixels = new Uint32Array(
        ctx.getImageData(0, 0, surface.width, surface.height).data.buffer,
      );
      return new Set(pixels).size;
    }, image);
    assert.ok(colors > 200, `bare ${colors} farger`);
  });
});
