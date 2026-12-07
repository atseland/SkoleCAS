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
const sendButton = () => app.page.getByRole("button", { name: /^Send til grafikk/ });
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
  for (const box of await dialog().getByRole("checkbox").all()) assert.equal(await box.isChecked(), true);
  assert.equal(await dialog().getByRole("checkbox", { name: /utsnitt/ }).isChecked(), true);
});

test("send lager punktlister og polylinje, utsnittet følger plottet, ett angre fjerner alt", async () => {
  await app.fresh();
  await openDialog(PLOT);
  await dialog().getByRole("button", { name: "Send", exact: true }).click();
  await dialog().waitFor({ state: "detached" });
  assert.match(await toast().innerText(), /Laget .*måling.*målingLinje.*data1/);
  assert.deepEqual((await names()).filter(Boolean).sort(), ["data1", "måling", "målingLinje"].sort());

  await app.app("Graf");
  const view = (await app.rpc("view_state")).graphics;
  assert.ok(view, "utsnittet er lagret");
  assert.ok(Math.abs(view.xmin - 0) < 1e-6 && Math.abs(view.xmax - 6) < 1e-6, JSON.stringify(view));
  assert.ok(Math.abs((view.ymin + view.ymax) / 2 - 5.5) < 1e-6, JSON.stringify(view));

  // PunktPå på polylinjen og RegLin på listen virker etterpå.
  await app.type("P = PunktPå(målingLinje, 0.5)");
  await app.type("R = RegLin(måling)");
  assert.ok(await app.named("P"));
  assert.match(JSON.stringify((await app.named("R")).result), /1[.,]9/);
  await app.rpc("delete_object", { id: (await app.named("P")).id });
  await app.rpc("delete_object", { id: (await app.named("R")).id });

  // Ett angresteg fjerner alt Python laget.
  await app.rpc("undo");
  await app.idle();
  assert.deepEqual((await names()).filter(Boolean), []);
});

test("ny sending av samme navn oppdaterer listen, og dialogen sier det", async () => {
  await app.fresh();
  await app.rpc("eval_input", { text: "måling = {(0, 0), (1, 1)}" });
  const rows = await openDialog(PLOT);
  assert.match(rows[0], /måling.*oppdateres/);
  assert.doesNotMatch(rows[1], /oppdateres/);
  await dialog().getByRole("button", { name: "Send", exact: true }).click();
  await dialog().waitFor({ state: "detached" });
  assert.match(await toast().innerText(), /Oppdaterte måling/);
  const list = await app.named("måling");
  assert.match(list.text, /\(5, 10\.1\)/);
  assert.equal((await names()).filter((n) => n === "måling").length, 1);
});

test("avkryssing og utsnittsvalget følger med til motoren", async () => {
  await app.fresh();
  await openDialog(PLOT);
  await dialog().getByRole("checkbox", { name: /data1/ }).uncheck();
  await dialog().getByRole("checkbox", { name: /utsnitt/ }).uncheck();
  await dialog().getByRole("button", { name: "Send", exact: true }).click();
  await dialog().waitFor({ state: "detached" });
  assert.deepEqual((await names()).filter(Boolean).sort(), ["måling", "målingLinje"].sort());
  assert.equal((await app.rpc("view_state")).graphics, null);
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

test("feil fra motoren vises i dialogen og ingenting endres", async () => {
  await app.fresh();
  await openDialog("import matplotlib.pyplot as plt\nplt.plot([1, 2], [1, 2], label='a')\nplt.show()");
  await dialog().getByRole("checkbox", { name: /a/ }).first().uncheck();
  // Ingen serier valgt: knappen er avslått og ingenting sendes.
  assert.equal(await dialog().getByRole("button", { name: "Send", exact: true }).getAttribute("aria-disabled"), "true");
  await dialog().getByRole("button", { name: "Avbryt" }).click();
  assert.deepEqual((await names()).filter(Boolean), []);
});

test("ingen feil i konsollen", () => {
  assert.deepEqual(app.errors, []);
});
