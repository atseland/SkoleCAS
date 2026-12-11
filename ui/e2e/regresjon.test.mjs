// Regresjon i CAS-panelet (docs/regresjon.md): måledata skrives i en x/y-tabell og blir raden
// `data := {…}`, modellene vises med R², «Bruk modellen» skriver `f(x) := RegLin(data)`, og
// modellen følger med når et tall rettes. Inngang A er knappen i CAS-hodet, inngang B «Regresjon …»
// under datalisten. Det som står i tabellen, blir med ved oppgavebytte, i besvarelsen og i PDF-en.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("regresjon i CAS", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(async () => {
    await t.reset();
    await t.casOpen();
  });
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const header = () => t.page.locator("#panel-cas .panelhode");
  const panel = () => t.page.locator(".regression-panel");
  const cell = (axis, row) =>
    panel().getByRole("textbox", { name: `${axis} i rad ${row}`, exact: true });
  const model = (kind) => panel().locator(`[data-model="${kind}"]`);
  const inputs = async () => (await t.casRows()).map((r) => r.input);

  async function open() {
    await header().getByRole("button", { name: "Regresjon", exact: true }).click();
    await cell("x", 1).waitFor();
  }

  /** Skriv punktene med Tab og Enter, som i et regneark. */
  async function typePoints(points) {
    await cell("x", 1).click();
    for (const [x, y] of points) {
      await t.page.keyboard.type(x);
      await t.page.keyboard.press("Tab");
      await t.page.keyboard.type(y);
      await t.page.keyboard.press("Enter");
    }
  }

  const rowWith = (text) => t.until(async () => (await inputs()).includes(text) || undefined, text);

  it("tabellen lager dataraden, modellen tegnes og følger med når et tall rettes", async () => {
    await open();
    await typePoints([
      ["1", "2"],
      ["2", "4.1"],
      ["3", "5.9"],
      ["4", "8.2"],
    ]);
    await rowWith("data := {(1, 2), (2, 4.1), (3, 5.9), (4, 8.2)}");
    assert.equal((await t.casRows()).length, 1, "én rad for dataene");
    // Punktene tegnes, og måledata kan ikke dras (Q7).
    const points = await t.drawn("data");
    assert.ok(points.length >= 4, JSON.stringify(points));
    assert.ok(
      points.every((p) => !p.draggable),
      "punktene kan dras",
    );

    // Modellene står med R², med punktum som motorens tall ellers, og y = k/x passer.
    await t.until(
      async () => /R² = 0\.99/.test(await model("linear").innerText()) || undefined,
      "R² for lineær",
    );
    assert.match(await model("proportional").innerText(), /gjennom origo/);
    await model("linear").getByRole("radio").check();
    await panel().getByRole("button", { name: "Bruk modellen", exact: true }).click();
    await rowWith("f(x) := RegLin(data)");
    // Visningen står åpen etter «Bruk», og tilbakepilen lukker.
    assert.equal(await panel().count(), 1);
    await header().getByRole("button", { name: "Tilbake til CAS", exact: true }).click();
    await panel().waitFor({ state: "detached" });

    await t.casType("f(10)");
    const answer = async () => (await t.casRows()).find((r) => r.input === "f(10)")?.output?.text;
    const first = await answer();
    assert.match(first, /^20\.\d/);

    // Inngang B: «Regresjon …» under dataraden åpner visningen med dataene.
    await t.casLine(1).click();
    await t.casLine(1).getByRole("button", { name: "Regresjon …", exact: true }).click();
    await t.until(
      async () => (await cell("y", 2).inputValue()) === "4.1" || undefined,
      "dataene i tabellen",
    );
    await cell("y", 2).fill("5");
    await cell("y", 2).press("Enter");
    await rowWith("data := {(1, 2), (2, 5), (3, 5.9), (4, 8.2)}");
    await t.until(
      async () => ((await answer()) !== first ? true : undefined),
      "f(10) følger dataene",
    );
  });

  it("to kolonner kan limes inn, og «+ Nytt» gir data_2", async () => {
    await open();
    await cell("x", 1).click();
    await t.page.evaluate(() => {
      const data = new DataTransfer();
      data.setData("text/plain", "0\t1,5\n1\t3\n2\t6\n3\t12\n");
      document.activeElement.dispatchEvent(
        new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }),
      );
    });
    await rowWith("data := {(0, 1.5), (1, 3), (2, 6), (3, 12)}");
    // Kommaet fra regnearket er gjort om til punktum, og eleven får vite det.
    assert.equal(await cell("y", 1).inputValue(), "1.5");
    await t.until(
      async () =>
        /Desimalkomma er gjort om til punktum i 1 tall/.test(
          await t.page.locator("body").innerText(),
        ) || undefined,
      "beskjed om komma",
    );
    // Eksponentiell passer eksakt; omvendt proporsjonal står som utilgjengelig med grunnen.
    await t.until(
      async () => /R² = 1\.0000/.test(await model("exponential").innerText()) || undefined,
      "R²",
    );
    assert.equal(await model("inverseProportional").getByRole("radio").isDisabled(), true);
    assert.match(await model("inverseProportional").innerText(), /ingen x-verdi kan være 0/);

    const first = "data := {(0, 1.5), (1, 3), (2, 6), (3, 12)}";
    await panel().getByRole("button", { name: "+ Nytt", exact: true }).click();
    await t.until(async () => (await cell("x", 1).inputValue()) === "" || undefined, "tom tabell");
    // «+ Nytt» lager ingen rad før det står noe i tabellen.
    await t.idle();
    assert.deepEqual(await inputs(), [first]);
    await typePoints([["5", "5"]]);
    await rowWith("data_2 := {(5, 5)}");

    // Bytte datasett i listen rører ingen av dem.
    const choice = panel().getByRole("combobox", { name: "Datasett", exact: true });
    await choice.selectOption({ label: "data" });
    await t.until(
      async () => (await cell("y", 4).inputValue()) === "12" || undefined,
      "data i tabellen",
    );
    await choice.selectOption({ label: "data_2" });
    await t.until(
      async () => (await cell("x", 1).inputValue()) === "5" || undefined,
      "data_2 i tabellen",
    );
    await t.idle();
    assert.deepEqual(await inputs(), [first, "data_2 := {(5, 5)}"]);
  });

  /** Lim inn `text` i feltet som har fokus. */
  const pasteText = (text) =>
    t.page.evaluate((text) => {
      const data = new DataTransfer();
      data.setData("text/plain", text);
      document.activeElement.dispatchEvent(
        new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }),
      );
    }, text);

  it("et utklipp gjelder som det står: tom y er tom, og en tvetydig linje gjettes ikke", async () => {
    await open();
    await typePoints([
      ["1", "2"],
      ["2", "4"],
    ]);
    await rowWith("data := {(1, 2), (2, 4)}");
    // Mellomrom som tusenskille: tre deler, så ingenting limes inn.
    await cell("x", 1).click();
    await pasteText("1 234,5 6,7\n3 9\n");
    await t.until(
      async () => /Linje 1 i utklippet/.test(await panel().innerText()) || undefined,
      "melding",
    );
    assert.equal(await cell("x", 1).inputValue(), "1");
    // To kolonner med tom y: punktet får ikke beholde den gamle y-en.
    await pasteText("5\t\n");
    await t.until(async () => (await cell("x", 1).inputValue()) === "5" || undefined, "x limt inn");
    assert.equal(await cell("y", 1).inputValue(), "");
    await rowWith("data := {(2, 4)}");
  });

  it("et tall skrevet med komma gir forklaringen og blir ikke en rad", async () => {
    await open();
    await typePoints([["1", "2,5"]]);
    await t.until(
      async () => /Bruk punktum som desimaltegn: 2\.5/.test(await panel().innerText()) || undefined,
      "melding",
    );
    await t.idle();
    assert.deepEqual(await inputs(), []);
    await cell("y", 1).fill("2.5");
    await cell("y", 1).press("Enter");
    await rowWith("data := {(1, 2.5)}");
  });

  // Solid 2-grunnlaget (fase1-funn R1): det som sendes etter «Fjern rad», er tabellen uten raden.
  it("«Fjern rad» sender tabellen uten raden", async () => {
    await open();
    await typePoints([
      ["1", "2"],
      ["2", "4"],
      ["3", "6"],
    ]);
    await rowWith("data := {(1, 2), (2, 4), (3, 6)}");
    await panel().getByRole("button", { name: "Fjern rad 2", exact: true }).click();
    await rowWith("data := {(1, 2), (3, 6)}");
  });

  // Solid 2-grunnlaget (fase1-funn R3): sjekken av om feltene er rene tall, gjelder teksten slik den
  // er etter tastetrykket, så punktene tegnes straks feltet er rettet.
  it("punktene sendes mens eleven skriver, straks et felt er rettet til et tall", async () => {
    await open();
    await cell("x", 1).click();
    await t.page.keyboard.type("1");
    await t.page.keyboard.press("Tab");
    const sent = [];
    const listen = (r) => {
      const body = r.postDataJSON?.();
      if (body?.command === "regression_data_set") sent.push(body.args?.rows);
    };
    t.page.on("request", listen);
    await t.page.keyboard.type("2a");
    await t.page.waitForTimeout(500);
    await t.idle();
    t.page.off("request", listen);
    assert.deepEqual(await inputs(), [], "ingenting lagret med en bokstav i feltet");
    assert.deepEqual(sent, [], "ingenting sendt til motoren med en bokstav i feltet");
    // Feltet beholder fokus: ingen Enter og ingen blur.
    await t.page.keyboard.press("Backspace");
    await rowWith("data := {(1, 2)}");
    assert.equal(await cell("y", 1).evaluate((el) => el === document.activeElement), true);
  });

  it("R² og «Bruk modellen» venter på svaret for valgene slik de er nå", async () => {
    await open();
    await typePoints([
      ["1", "2"],
      ["2", "4"],
      ["3", "6.5"],
    ]);
    await rowWith("data := {(1, 2), (2, 4), (3, 6.5)}");
    const apply = panel().getByRole("button", { name: "Bruk modellen", exact: true });
    await model("linear").getByRole("radio").check();
    await t.until(async () => (await apply.isEnabled()) || undefined, "Bruk er klar");
    // Graden byttes: i samme øyeblikk gjelder ikke svaret lenger.
    const disabled = await t.page.evaluate(() => {
      const degree = document.querySelector('[data-model="polynomial"] select');
      degree.value = "7";
      degree.dispatchEvent(new Event("change", { bubbles: true }));
      return document.querySelector(".regression-actions button").disabled;
    });
    assert.equal(disabled, true, "Bruk venter på svaret");
    await t.until(async () => (await apply.isEnabled()) || undefined, "Bruk er klar igjen");
    // Grad 7 passer ikke tre punkter: grunnen står, og R² for grad 2 er borte.
    await t.until(
      async () => (await model("polynomial").getByRole("radio").isDisabled()) || undefined,
      "grad 7",
    );
    assert.doesNotMatch(await model("polynomial").innerText(), /R²/);
  });

  it("et avvist punkt stopper oppgavebyttet, og utkastet står", async () => {
    await open();
    await typePoints([["1", "2"]]);
    await rowWith("data := {(1, 2)}");
    await cell("x", 2).click();
    await t.page.keyboard.type("2");
    await t.page.keyboard.press("Tab");
    await t.page.keyboard.type("abc");
    await t.page.getByRole("button", { name: "Ny oppgave", exact: true }).click();
    await t.until(
      async () => (await panel().locator(".error").count()) > 0 || undefined,
      "feilen ved tabellen",
    );
    await t.idle();
    const tabs = t.page.getByRole("tablist", { name: "Oppgave", exact: true }).getByRole("tab");
    assert.equal(await tabs.count(), 1, "ingen ny oppgave");
    assert.equal(await cell("y", 2).inputValue(), "abc");
    assert.deepEqual(await inputs(), ["data := {(1, 2)}"]);
  });

  it("en tømt tabell holder på datasettet", async () => {
    await open();
    await typePoints([["1", "2"]]);
    await rowWith("data := {(1, 2)}");
    // y rettes: feltet tømmes, eleven tenker seg om, og skriver et nytt tall.
    await cell("y", 1).fill("");
    await rowWith("data := {}");
    await t.page.waitForTimeout(500);
    assert.equal(await cell("x", 1).inputValue(), "1");
    await cell("y", 1).fill("7");
    await rowWith("data := {(1, 7)}");
    assert.equal((await t.casRows()).length, 1);
  });

  it("det som står i tabellen, blir med ved oppgavebytte, i besvarelsen og i PDF-en", async () => {
    await open();
    await typePoints([
      ["1", "1"],
      ["2", "2"],
    ]);
    await rowWith("data := {(1, 1), (2, 2)}");
    await model("proportional").getByRole("radio").check();
    await panel().getByRole("button", { name: "Bruk modellen", exact: true }).click();
    await rowWith("f(x) := RegProp(data)");
    // Et tall skrevet uten Enter sendes før oppgaven byttes.
    await cell("x", 3).click();
    await t.page.keyboard.type("3");
    await t.page.keyboard.press("Tab");
    await t.page.keyboard.type("3");
    await t.page.getByRole("button", { name: "Ny oppgave", exact: true }).click();
    const tab = (name) =>
      t.page
        .getByRole("tablist", { name: "Oppgave", exact: true })
        .getByRole("tab", { name, exact: true });
    await t.until(
      async () => (await tab("Oppgave 2").getAttribute("aria-selected")) === "true" || undefined,
      "oppgave 2",
    );
    await t.idle();
    assert.deepEqual(await inputs(), [], "oppgave 2 er tom");
    await tab("Oppgave 1").click();
    await t.until(
      async () => (await tab("Oppgave 1").getAttribute("aria-selected")) === "true" || undefined,
      "oppgave 1",
    );
    await rowWith("data := {(1, 1), (2, 2), (3, 3)}");
    // Besvarelsen og PDF-en bygger på de samme radene.
    const view = JSON.stringify(await t.rpc("delivery_view"));
    assert.ok(view.includes("data := {(1, 1), (2, 2), (3, 3)}"), view.slice(0, 400));
    assert.ok(view.includes("f(x) := RegProp(data)"));
  });
});
