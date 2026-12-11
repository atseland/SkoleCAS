// «Send til grafikk»: figurens linjer og punktsett blir objekter i SkoleCAS (python_to_graphics),
// med ett angresteg, utsnittet fra plottet, uttynning over taket og oppdatering ved ny sending.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { start } from "./python-harness.mjs";

let app;
before(async () => (app = await start()));
after(() => app?.stop());

const PLOT = [
  "import matplotlib.pyplot as plt",
  "x = [1, 2, 3, 4, 5]",
  "y = [2.1, 3.9, 6.2, 7.8, 10.1]",
  'plt.plot(x, y, label="måling")',
  "plt.scatter(x, y)",
  "plt.xlim(0, 6)",
  "plt.ylim(-1, 12)",
  "plt.show()",
].join("\n");

async function runCode(code) {
  await app.setCode(code);
  await app.run();
  await app.finished();
}

const dialog = () => app.page.getByRole("dialog", { name: /Send figur 1 til grafikk/ });
const sendButton = () => app.page.getByRole("button", { name: /^Send til CAS og grafikk/ });
const toast = () => app.page.locator('.toasts [role="status"]');
const names = async () => (await app.objects()).map((o) => o.name);

/** Kjør koden, åpne dialogen og gi radene (tekst) i den. */
async function openDialog(code) {
  await runCode(code);
  await sendButton().click();
  await dialog().waitFor();
  return dialog().locator("li").allInnerTexts();
}

test("dialogen viser navn og antall, alt avkrysset, og utsnittet er på", async () => {
  await app.fresh();
  const rows = await openDialog(PLOT);
  assert.equal(rows.length, 2);
  assert.match(rows[0], /måling.*linje.*5 punkter/);
  assert.match(rows[1], /data1.*punktsett.*5 punkter/);
  for (const box of await dialog().getByRole("checkbox").all())
    assert.equal(await box.isChecked(), true);
  assert.equal(
    await dialog()
      .getByRole("checkbox", { name: /utsnitt/ })
      .isChecked(),
    true,
  );
});

test("send lager punktlister og polylinje, utsnittet følger plottet, ett angre fjerner alt", async () => {
  await app.fresh();
  await openDialog(PLOT);
  await dialog().getByRole("button", { name: "Send", exact: true }).click();
  await dialog().waitFor({ state: "detached" });
  assert.match(await toast().innerText(), /Laget .*måling.*målingLinje.*data1/);
  assert.deepEqual(
    (await names()).filter(Boolean).sort(),
    ["data1", "måling", "målingLinje"].sort(),
  );

  const view = (await app.rpc("view_state")).graphics;
  assert.ok(view, "utsnittet er lagret");
  assert.ok(Math.abs(view.xmin - 0) < 1e-6 && Math.abs(view.xmax - 6) < 1e-6, JSON.stringify(view));
  assert.ok(Math.abs((view.ymin + view.ymax) / 2 - 5.5) < 1e-6, JSON.stringify(view));

  // Hver serie står som en rad i CAS (0R R1), og radene vises i delappen.
  await app.app("2D");
  await app.page.locator(".cas-row").nth(2).waitFor();
  const inputs = (await app.rpc("cas_rows")).map((r) => r.input);
  assert.deepEqual(
    inputs.map((i) => i.split(" :=")[0]),
    ["måling", "målingLinje", "data1"],
  );

  // Ett angresteg fjerner alt Python laget (utsnittet blir stående), og gjentak får det tilbake.
  await app.rpc("undo");
  await app.idle();
  assert.deepEqual((await names()).filter(Boolean), []);
  await app.rpc("redo");
  await app.idle();
  assert.equal((await names()).filter(Boolean).length, 3);

  // PunktPå på polylinjen og RegLin på listen virker etterpå.
  await app.page.reload();
  await app.idle();
  await app.app("2D");
  await app.type("P = PunktPå(målingLinje, 0.5)");
  await app.type("R = RegLin(måling)");
  assert.ok(await app.named("P"));
  assert.match(JSON.stringify((await app.named("R")).result), /1[.,]9/);
});

test("ny sending av samme navn oppdaterer listen, og dialogen sier det", async () => {
  await app.fresh();
  await openDialog(PLOT);
  await dialog().getByRole("button", { name: "Send", exact: true }).click();
  await dialog().waitFor({ state: "detached" });
  const before = await app.named("måling");
  const rows = await openDialog(PLOT.replace("10.1]", "20.5]"));
  assert.match(rows[0], /måling.*oppdateres/);
  assert.doesNotMatch(rows[1], /oppdateres/);
  await dialog().getByRole("button", { name: "Send", exact: true }).click();
  await dialog().waitFor({ state: "detached" });
  assert.match(await toast().innerText(), /Oppdaterte måling/);
  const list = await app.named("måling");
  assert.equal(list.id, before.id);
  assert.match(list.text, /20\.5/);
  assert.equal((await names()).filter((n) => n === "måling").length, 1);
  // R-d (brukerens valg 2026-12-09, Q10): en ny sending er ingen ny definisjon.
  const cas = await app.rpc("cas_rows");
  assert.equal(cas.filter((r) => r.defines === "måling").length, 1, "måling har én rad");
  assert.ok(
    cas.every((r) => !r.error),
    JSON.stringify(cas.map((r) => r.error)),
  );
});

test("avkryssing og utsnittsvalget følger med til motoren", async () => {
  await app.fresh();
  const before = (await app.rpc("view_state")).graphics;
  await openDialog(PLOT);
  await dialog().getByRole("checkbox", { name: /data1/ }).uncheck();
  await dialog()
    .getByRole("checkbox", { name: /utsnitt/ })
    .uncheck();
  await dialog().getByRole("button", { name: "Send", exact: true }).click();
  await dialog().waitFor({ state: "detached" });
  assert.deepEqual((await names()).filter(Boolean).sort(), ["måling", "målingLinje"].sort());
  // Uten valget står utsnittet slik det var, ikke plottets 0 til 6. Standardutsnittet kan selv
  // gå til omtrent 6, så det sammenlignes med utsnittet før sendingen.
  const view = (await app.rpc("view_state")).graphics;
  assert.deepEqual(view, before);
});

test("over 5 000 punkter gir beskjed om uttynning", async () => {
  await app.fresh();
  await openDialog(
    'import numpy as np\nimport matplotlib.pyplot as plt\nx = np.linspace(0, 10, 12000)\nplt.plot(x, np.sin(x), label="Måling")\nplt.show()',
  );
  assert.match(await dialog().innerText(), /12\s000 punkter/);
  await dialog().getByRole("button", { name: "Send", exact: true }).click();
  await dialog().waitFor({ state: "detached" });
  assert.match(await toast().innerText(), /Måling: 12\s000 punkter ble til 5\s000/);
});

test("figurer uten linjer eller punkter har ikke knappen", async () => {
  await app.fresh();
  await runCode("import matplotlib.pyplot as plt\nplt.bar([1, 2, 3], [3, 1, 2])\nplt.show()");
  assert.equal(await app.page.locator(".python-figure").count(), 1);
  assert.equal(await sendButton().count(), 0);
});

test("uten valgt serie er Send avslått og ingenting sendes", async () => {
  await app.fresh();
  await openDialog(
    "import matplotlib.pyplot as plt\nplt.plot([1, 2], [1, 2], label='a')\nplt.show()",
  );
  await dialog().getByRole("checkbox", { name: /a/ }).first().uncheck();
  // Ingen serier valgt: knappen er avslått og ingenting sendes.
  assert.equal(
    await dialog().getByRole("button", { name: "Send", exact: true }).getAttribute("aria-disabled"),
    "true",
  );
  await dialog().getByRole("button", { name: "Avbryt" }).click();
  assert.deepEqual((await names()).filter(Boolean), []);
});

test("feil fra motoren (for mange serier) vises i dialogen og ingenting endres", async () => {
  await app.fresh();
  await openDialog(
    "import matplotlib.pyplot as plt\nfor i in range(51):\n    plt.plot([0, 1], [i, i + 1])\nplt.show()",
  );
  await dialog().getByRole("button", { name: "Send", exact: true }).click();
  await dialog().getByRole("alert").waitFor();
  assert.match(await dialog().getByRole("alert").innerText(), /serier/i);
  assert.deepEqual((await names()).filter(Boolean), []);
});

test("brudd i en linje (NaN) gir en polylinje med flere deler", async () => {
  await app.fresh();
  await openDialog(
    [
      "import numpy as np",
      "import matplotlib.pyplot as plt",
      "x = np.linspace(-1.4, 1.4, 41)",
      "y = np.where(np.abs(x) < 0.05, np.nan, 1 / x)",
      'plt.plot(x, y, label="brudd")',
      "plt.show()",
    ].join("\n"),
  );
  await dialog().getByRole("button", { name: "Send", exact: true }).click();
  await dialog().waitFor({ state: "detached" });
  const { id } = await app.named("bruddLinje");
  const { items } = await app.rpc("draw_list", {
    view: "graphics",
    viewport: { xmin: -2, xmax: 2, ymin: -20, ymax: 20, widthPx: 960, heightPx: 720 },
  });
  const parts = items.filter((i) => i.type === "polyline" && i.object === id).map((i) => i.points);
  assert.equal(parts.length, 2, "ett brudd ved x = 0 gir to deler");
  assert.ok(parts[0].every((p) => p[0] < 0) && parts[1].every((p) => p[0] > 0));
});

test("ingen feil i konsollen", () => {
  assert.deepEqual(app.errors, []);
});
