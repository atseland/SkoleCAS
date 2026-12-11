// Navneforslag etter punktum: medlemmer av importerte moduler (pythonMembers.json), og ingenting ellers.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { start } from "./python-harness.mjs";

let app;
before(async () => (app = await start()));
after(() => app?.stop());

const list = () => app.page.locator(".cm-tooltip-autocomplete");
const options = () => list().locator("li").allInnerTexts();
const lines = async () =>
  (await app.page.locator(".cm-line").allInnerTexts()).map((l) => l.trimEnd());

/** Ny kode, markøren til slutt. */
async function begin(code) {
  await app.setCode(code);
  await app.page.locator(".cm-content").click();
  await app.page.keyboard.press("ControlOrMeta+End");
}

/** Skriv i editoren som en elev, tegn for tegn. */
async function type(text) {
  await app.page.keyboard.type(text, { delay: 20 });
}

/** Ingen liste etter pausen (200 ms) og litt til. */
async function noList() {
  await app.page.waitForTimeout(600);
  assert.equal(
    await list().count(),
    0,
    (await list().count()) ? (await options()).join(" | ") : "",
  );
}

test("import numpy as np: np.lin foreslår linspace først; Tab setter inn navnet uten parenteser", async () => {
  await begin("import numpy as np\n");
  await type("x = np.lin");
  await list().waitFor();
  const found = await options();
  assert.equal(found[0], "linspace", found.join(" | "));
  assert.ok(found.includes("linalg"), found.join(" | "));
  await app.page.keyboard.press("Tab");
  assert.equal((await lines())[1], "x = np.linspace");
});

test("forslagene kommer også rett etter punktumet, og alle er navn fra oppslaget", async () => {
  await begin("import numpy as np\n");
  await type("np.");
  await list().waitFor();
  const found = await options();
  for (const name of found)
    assert.ok(
      ["arange", "array", "cos", "exp", "linspace", "log"].includes(name),
      found.join(" | "),
    );
});

test("matplotlib.pyplot as plt: plt.xl foreslår xlabel", async () => {
  await begin("import matplotlib.pyplot as plt\n");
  await type("plt.xl");
  await list().waitFor();
  assert.deepEqual((await options()).slice(0, 2), ["xlabel", "xlim"]);
});

test("from scipy import stats: stats.lin foreslår linregress", async () => {
  await begin("from scipy import stats\n");
  await type("stats.lin");
  await list().waitFor();
  assert.equal((await options())[0], "linregress");
});

test("from … import … as: opt.cur foreslår curve_fit", async () => {
  await begin("from scipy import optimize as opt\n");
  await type("opt.cur");
  await list().waitFor();
  assert.equal((await options())[0], "curve_fit");
});

test("undermoduler: np.random.ran foreslår numpy.random", async () => {
  await begin("import numpy as np\n");
  await type("np.random.ran");
  await list().waitFor();
  const found = await options();
  assert.ok(found.includes("randint") && found.includes("random"), found.join(" | "));
  assert.ok(!found.includes("linspace"), found.join(" | "));
});

test("math og random uten alias", async () => {
  await begin("import math\nimport random\n");
  await type("math.sq");
  await list().waitFor();
  assert.equal((await options())[0], "sqrt");
  await app.page.keyboard.press("Tab");
  await type("\nrandom.rand");
  await list().waitFor();
  assert.equal((await options())[0], "randint");
});

test("uten import kommer ingen forslag etter np.", async () => {
  await begin("x = 1\n");
  await type("np.");
  await noList();
  await type("lin");
  await noList();
});

test("ingen forslag etter punktum på ukjente objekter (liste.)", async () => {
  await begin("import numpy as np\nliste = [1, 2]\n");
  await type("liste.");
  await noList();
  await type("app");
  await noList();
});

test("ingen forslag i tekst eller kommentarer", async () => {
  await begin("import numpy as np\n");
  await type('print("np.lin');
  await noList();
  await begin("import numpy as np\n");
  await type("# np.lin");
  await noList();
});

test("Escape lukker listen til neste ord", async () => {
  await begin("import numpy as np\n");
  await type("np.");
  await list().waitFor();
  await app.page.keyboard.press("Escape");
  await type("li");
  await noList();
  await type(" + np.ar");
  await list().waitFor();
  assert.ok((await options()).includes("arange"));
});

test("ingen feil i konsollen", () => {
  assert.deepEqual(app.errors, []);
});
