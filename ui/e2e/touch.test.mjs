// To fingre på lerretet: panorer og klyp, i 2D og i 3D. Pekerne lages i den hodeløse siden.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { GL, near, start } from "./harness.mjs";

let t;

describe("Klyp med to fingre", () => {
  before(async () => (t = await start({ args: GL })), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  /**
   * Sett to fingre 50 piksler til hver side av midten av lerretet, og dra den høyre 100 piksler
   * utover: avstanden dobles, og midtpunktet flyttes 50 piksler.
   */
  async function pinch(selector) {
    await t.idle();
    await t.page.locator(selector).evaluate((canvas) => {
      // En peker laget her er ikke aktiv, så den kan ikke fanges.
      canvas.setPointerCapture = () => {};
      const box = canvas.getBoundingClientRect();
      const [x, y] = [box.left + box.width / 2, box.top + box.height / 2];
      const send = (type, pointerId, dx) =>
        canvas.dispatchEvent(
          new PointerEvent(type, {
            pointerId,
            pointerType: "touch",
            button: 0,
            clientX: x + dx,
            clientY: y,
            bubbles: true,
          }),
        );
      send("pointerdown", 11, -50);
      send("pointerdown", 12, 50);
      send("pointermove", 12, 150);
      send("pointerup", 12, 150);
      send("pointerup", 11, -50);
    });
    await t.idle();
  }

  it("zoomer 2D om midten mellom fingrene og følger dem", async () => {
    let viewport;
    const record = (request) => {
      if (!request.url().endsWith("/rpc")) return;
      const { command, args } = request.postDataJSON();
      if (command === "draw_list") viewport = args.viewport;
    };
    t.page.on("request", record);
    try {
      await pinch(".graphics canvas");
    } finally {
      t.page.off("request", record);
    }
    // Målestokken går fra 60 til 120 piksler per enhet, og origo havner mellom fingrene.
    const { xmin, xmax, ymin, ymax, widthPx, heightPx } = viewport;
    near(xmax - xmin, widthPx / 120);
    near(ymax - ymin, heightPx / 120);
    near(xmin, -(widthPx / 2 + 50) / 120);
    near(ymax, heightPx / 240);
  });

  it("zoomer 3D uten å rotere", async () => {
    await t.app("3D");
    await t.page.locator(".space[data-quality]").waitFor();
    const read = (name) => t.page.locator(".space").getAttribute(`data-${name}`).then(Number);
    const [half, azimuth, elevation] = [
      await read("half"),
      await read("azimuth"),
      await read("elevation"),
    ];
    await pinch(".space canvas");
    near(await read("half"), half / 2, 2e-3);
    near(await read("azimuth"), azimuth);
    near(await read("elevation"), elevation);
  });
});
