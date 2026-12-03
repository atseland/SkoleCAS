import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("ytelse: bevegelser i nettleseren", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  /** Bevegelsen er avsluttet av grensesnittet når det ikke er noe igjen å avslutte. */
  const released = async () => !(await t.rpc("end_gesture", {}));

  it("slipper glideren, og ingenting blir stående og vente", async () => {
    await t.type("a = 1");
    await t.type("g = Deriver(a*x^3 + x, x)");
    const sent = [];
    t.page.on("request", (r) => {
      const command = r.postDataJSON?.()?.command;
      if (command === "set_slider" || command === "end_gesture") sent.push(command);
    });
    await t.page.getByRole("slider", { name: "Glider a" }).fill("2");
    await t.until(async () => sent.includes("end_gesture"), "at glideren slippes");
    // Slippet sendes etter den siste verdien, så det ikke åpner en ny bevegelse.
    assert.deepEqual(sent, ["set_slider", "end_gesture"]);
    assert.equal((await t.named("a")).slider.value, 2);
    assert.ok(await released());
    const objects = await t.objects();
    assert.ok(objects.every((o) => !o.pending));
    assert.match((await t.named("g")).text, /Deriver/);
  });

  it("slipper punktet etter en drabevegelse, som blir ett angresteg", async () => {
    await t.type("A = (0, 0)");
    const sent = [];
    t.page.on("request", (r) => {
      const command = r.postDataJSON?.()?.command;
      if (command === "end_gesture") sent.push(command);
    });
    await t.drag([0, 0], [2, 1]);
    await t.until(async () => sent.length === 1, "at punktet slippes");
    assert.ok(await released());
    assert.equal((await t.named("A")).decimalValue, null);
    assert.match((await t.named("A")).text, /\(2, 1\)/);
    await t.rpc("undo");
    assert.match((await t.named("A")).text, /\(0, 0\)/);
  });
});
