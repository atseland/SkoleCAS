// Skallet og eksamensmodus: en panic i motoren, loggen etter en omstart og lukking under eksamen.
import assert from "node:assert/strict";
import { after, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";
import { EXAM_SKIP } from "./exam-off.mjs";

describe("skallet", () => {
  let t;
  before(async () => {
    t = await start();
  });
  after(async () => {
    await t?.stop();
  });
  beforeEach(async () => {
    await t.reset();
  });

  /** Bytt ut neste kall til `command` med en panic i motoren. */
  async function panicOnNext(command, during) {
    let used = false;
    await t.page.route("**/rpc", async (route) => {
      const request = JSON.parse(route.request().postData());
      if (used || request.command !== command) return route.fallback();
      used = true;
      await route.continue({
        postData: JSON.stringify({ command: "test_panic", args: { during } }),
      });
    });
  }

  it("melder fra om en panic i motoren og arbeider videre", async () => {
    // I CAS blir rene tall ikke objekter, så testen bruker punkter.
    await t.type("A = (1, 1)");
    for (const during of ["transaction", "gesture"]) {
      await panicOnNext("cas_eval", during);
      const field = t.casField(2);
      await t.casEnter(2, "B = (2, 2)");
      const alert = t.page.getByRole("alert").filter({ hasText: "Noe gikk galt i SkoleCAS" });
      await alert.waitFor();
      await t.idle();
      // Inntastingen står igjen, og ingenting halvferdig er blitt til.
      assert.equal(await field.inputValue(), "B = (2, 2)");
      assert.deepEqual(
        (await t.objects()).map((o) => o.name),
        ["A"],
      );
      await t.page.unroute("**/rpc");
      await alert.getByRole("button", { name: "Lukk" }).click();
    }
    await t.type("C = A + (1, 0)");
    assert.equal((await t.objects()).length, 2);
    assert.deepEqual(t.errors, []);
  });

  it("har ikke menyvalget for eksamensmodus, og motoren avviser start", async () => {
    await t.page.getByRole("button", { name: "Arkiv" }).click();
    assert.equal(await t.page.getByRole("menuitem", { name: /eksamensmodus/i }).count(), 0);
    await t.page.keyboard.press("Escape");
    await assert.rejects(
      t.rpc("exam_start", { blockPaste: false, utcOffsetMinutes: 0 }),
      /avskrudd/,
    );
    assert.equal((await t.rpc("exam_status")).active, false);
  });

  it("viser eksamensloggen igjen etter en omstart til den er lukket", {
    skip: EXAM_SKIP,
  }, async () => {
    await t.rpc("exam_start", { blockPaste: false, utcOffsetMinutes: 0 });
    await t.rpc("exam_event", { kind: "focusLost" });
    // Under eksamen kan vinduet ikke lukkes.
    await assert.rejects(t.rpc("close_window", { save: false }), /eksamensmodus/);
    // En filvelger under eksamen står i loggen.
    await t.rpc("test_set_dialog_path", { name: "svar.skcas" });
    await t.rpc("save", {});
    await t.rpc("exam_end");
    await t.rpc("test_restart");
    await t.reload();

    const summary = t.dialog("Eksamensmodus er avsluttet");
    await summary.waitFor();
    const value = (term) =>
      summary
        .locator("dt", { hasText: new RegExp(`^${term}`) })
        .locator("+ dd")
        .innerText();
    assert.equal(await value("Fokus tapt$"), "1");
    assert.equal(await value("Forsøk på å lukke"), "1");
    assert.equal(await value("Filvelger framme"), "1");
    await summary.getByRole("button", { name: "Lukk" }).click();
    await t.until(async () => !(await t.rpc("exam_status")).logPending, "at loggen er sett");

    await t.reload();
    assert.equal(await summary.count(), 0);
    await t.menu("Siste eksamenslogg …", { exact: false });
    await summary.waitFor();
    assert.deepEqual(t.errors, []);
  });
});
