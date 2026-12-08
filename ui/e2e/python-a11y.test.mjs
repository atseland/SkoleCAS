// Universell utforming: axe-core (WCAG 2.1 A og AA) i tilstandene som betyr mest, i begge temaer.
import assert from "node:assert/strict";
import { after, before, describe, it } from "node:test";
import { injectAxe } from "./harness.mjs";
import { start } from "./python-harness.mjs";

const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"];

let app;
before(async () => (app = await start()));
after(() => app?.stop());

async function scan() {
  await injectAxe(app.page);
  const result = await app.page.evaluate(
    (tags) => window.axe.run(document, { runOnly: { type: "tag", values: tags } }),
    TAGS,
  );
  return result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
}

for (const scheme of ["light", "dark"]) {
  describe(`tema: ${scheme}`, () => {
    before(() => app.page.emulateMedia({ colorScheme: scheme }));

    it("klar", async () => {
      assert.deepEqual(await scan(), []);
    });

    it("venter på input()", async () => {
      await app.setCode('svar = input("Hvor gammel er du? ")\nprint(svar)');
      await app.run();
      await app.answerField().waitFor();
      assert.deepEqual(await scan(), []);
      await app.answerField().fill("15");
      await app.answerField().press("Enter");
      await app.finished();
    });

    it("feilkort og plott", async () => {
      await app.setCode("import matplotlib.pyplot as plt\nplt.plot([1, 2], [2, 1])\nplt.show()\ndef f(x):\n    return x / 0\nf(2)");
      await app.run();
      await app.finished();
      await app.page.locator(".python-error details summary").click();
      assert.deepEqual(await scan(), []);
    });

    it("filer: faner, skjema for ny fil og turtle", async () => {
      await app.setCode("import turtle\nturtle.speed(0)\nturtle.forward(50)\nopen('ut.txt', 'w').write('hei')");
      await app.run();
      await app.finished();
      await app.page.getByRole("button", { name: "Ny fil", exact: true }).click();
      await app.page.getByLabel("Navn på fila").fill("feil.exe");
      await app.page.getByRole("button", { name: "Lag", exact: true }).click();
      await app.page.locator(".python-files-problem").waitFor();
      assert.deepEqual(await scan(), []);
      await app.page.keyboard.press("Escape");
      await app.page.getByRole("tab", { name: "ut.txt" }).click();
      await app.page.getByRole("button", { name: "Program: åpne, eksporter og del" }).click();
      await app.page.getByRole("menuitem", { name: "Slett ut.txt" }).click();
      await app.page.getByRole("button", { name: "Slett", exact: true }).click();
      await app.page.getByRole("tab", { name: "main.py" }).waitFor();
    });

    it("Visning åpen, merknad fra sanntidssjekken, side ved side", async () => {
      await app.setCode("print(raduis)\nx = 1");
      await app.page.locator(".cm-lintRange-error").waitFor();
      await app.page.locator(".workspace").getByRole("button", { name: "Valg for Python" }).click();
      assert.deepEqual(await scan(), []);
      await app.page.keyboard.press("Escape");
    });
  });
}
