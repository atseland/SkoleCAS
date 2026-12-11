import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("Sannsynlighet", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const panel = () => t.page.getByRole("region", { name: "Sannsynlighet", exact: true });
  const output = () => panel().locator(".probability-value output");
  const field = (name) => panel().getByRole("textbox", { name, exact: true });
  const open = async () => {
    await t.app("Sannsynlighet");
    await output().waitFor();
  };
  const shows = (text) => t.until(async () => (await output().textContent()) === text, `«${text}»`);
  /** Skriv i et felt og bekreft med linjeskift. */
  const enter = async (name, text) => {
    // Et svar som er underveis, kan skrive feltet på nytt mellom utfylling og linjeskift.
    await t.idle();
    await field(name).fill(text);
    await field(name).press("Enter");
    await t.idle();
  };
  const stored = () => t.rpc("probability_settings");
  const choose = async (name) => {
    await t.idle();
    await panel().getByLabel("Fordeling", { exact: true }).selectOption(name);
    await t.idle();
  };
  const mode = async (name) => {
    await t.idle();
    await panel().getByRole("button", { name, exact: true }).click();
    await t.idle();
  };
  /** Sannsynligheten motoren gir for de lagrede innstillingene. */
  const computed = async () =>
    (await t.rpc("probability_compute", { settings: await stored() })).result.probability;

  it("gir fordelingene navn på samme form på alle språk", async () => {
    await open();
    const select = t.page.locator("#probability-distribution");
    const names = {
      nb: [
        "Binomisk fordeling",
        "Hypergeometrisk fordeling",
        "Poissonfordeling",
        "Normalfordeling",
        "Uniform fordeling",
        "Eksponentialfordeling",
        "Students t-fordeling",
        "Kjikvadratfordeling (χ²)",
      ],
      nn: [
        "Binomisk fordeling",
        "Hypergeometrisk fordeling",
        "Poissonfordeling",
        "Normalfordeling",
        "Uniform fordeling",
        "Eksponentialfordeling",
        "Students t-fordeling",
        "Kjikvadratfordeling (χ²)",
      ],
      en: [
        "Binomial distribution",
        "Hypergeometric distribution",
        "Poisson distribution",
        "Normal distribution",
        "Uniform distribution",
        "Exponential distribution",
        "Student's t distribution",
        "Chi-squared distribution (χ²)",
      ],
    };
    for (const [language, expected] of Object.entries(names)) {
      await t.language(language);
      await t.idle();
      assert.deepEqual(await select.locator("option").allInnerTexts(), expected, language);
    }
  });

  it("binomisk: P(X ≤ 3) med n = 10 og p = 0.5", async () => {
    await open();
    // Å bare se på panelet endrer ikke dokumentet.
    assert.equal((await t.rpc("document_state")).dirty, false);
    await enter("n", "10");
    await enter("p", "0.5");
    await enter("Øvre grense b", "3");
    await shows("P(X ≤ 3) = 0.171875");
    assert.ok(Math.abs((await computed()) - 0.171875) < 1e-12);
    assert.equal(await panel().locator("[data-moment=mean]").textContent(), "5");
    assert.equal(await panel().locator("[data-moment=variance]").textContent(), "2.5");
    // Resultatet leses opp.
    const live = panel().locator("[aria-live=polite]").filter({ hasText: "P(X ≤ 3)" });
    assert.match(await live.textContent(), /Binomisk fordeling\. P\(X ≤ 3\) er 17\.19 %/);

    await mode("P(X ≥ a)");
    await enter("Nedre grense a", "7");
    await shows("P(X ≥ 7) = 0.171875");

    await panel().getByRole("button", { name: "Tabell", exact: true }).click();
    const rows = panel().locator("tbody tr");
    await t.until(async () => (await rows.count()) === 11, "tabellen");
    assert.equal(await panel().locator("tbody tr.selected").count(), 4);
    assert.deepEqual(await panel().locator('tr[data-x="3"] td').allTextContents(), [
      "0.117188",
      "0.171875",
    ]);
  });

  it("normal: P(-1.96 ≤ Z ≤ 1.96) og den inverse", async () => {
    await open();
    await choose("normal");
    await mode("P(a ≤ X ≤ b)");
    await enter("Nedre grense a", "-1.96");
    await enter("Øvre grense b", "1.96");
    await shows("P(-1.96 ≤ X ≤ 1.96) = 0.950004");
    assert.ok(Math.abs((await computed()) - 0.95) < 1e-4);
    assert.ok(await panel().getByRole("button", { name: "Tabell", exact: true }).isDisabled());

    // Sannsynlighet til grense.
    await mode("P(X ≤ b)");
    await enter("Sannsynlighet", "0.975");
    await shows("P(X ≤ 1.959964) = 0.975");
    assert.equal(await field("Øvre grense b").inputValue(), "1.959964");
    await mode("P(a ≤ X ≤ b)");
    await enter("Sannsynlighet", "95 %");
    await shows("P(-1.959964 ≤ X ≤ 1.959964) = 0.95");
    await t.until(async () => (await stored()).a === "-1.959964", "lagrede grenser");

    await enter("Sannsynlighet", "2");
    await panel().getByRole("alert").getByText("Sannsynligheten må være større enn 0").waitFor();
    // Neste endring rydder bort det avviste tallet.
    await mode("P(X ≤ b)");
    await t.until(async () => (await field("Sannsynlighet").inputValue()) !== "2", "feltet");
    await enter("σ", "0");
    await panel().getByRole("alert").getByText("σ må være større enn 0.").waitFor();
    assert.equal(await field("σ").getAttribute("aria-invalid"), "true");
  });

  it("styrer grensene med tastaturet og viser grafen", async () => {
    await open();
    await enter("Øvre grense b", "3");
    await shows("P(X ≤ 3) = 0.171875");
    const chart = panel().getByRole("img", { name: "Graf over fordelingen" });
    await chart.focus();
    await t.page.keyboard.press("ArrowRight");
    await shows("P(X ≤ 4) = 0.376953");
    await field("Øvre grense b").press("ArrowDown");
    await shows("P(X ≤ 3) = 0.171875");
    // Lerretet tegnes i skjermens oppløsning.
    const sizes = await chart.evaluate((c) => [c.width, c.clientWidth, window.devicePixelRatio]);
    assert.ok(sizes[1] > 200);
    assert.equal(sizes[0], Math.round(sizes[1] * sizes[2]));
    const painted = () =>
      chart.evaluate((c) =>
        c
          .getContext("2d")
          .getImageData(0, 0, c.width, c.height)
          .data.some((v) => v !== 0),
      );
    await t.until(painted, "grafen");
    await chart.hover();
    await panel().locator(".probability-readout").getByText("P(X = x) =").waitFor();

    await panel().getByRole("button", { name: "Normaltilnærming", exact: true }).click();
    await panel().getByText("med heltallskorreksjon").waitFor();
    await panel().getByRole("button", { name: "Kumulativ", exact: true }).click();
    await t.until(async () => (await stored()).cumulative === true, "valget");
  });

  it("glideren endrer parameteren, og angring følger med", async () => {
    await open();
    await enter("Øvre grense b", "3");
    await panel().getByRole("slider", { name: "Glider for n" }).fill("20");
    await shows("P(X ≤ 3) = 0.001288");
    assert.equal(await field("n").inputValue(), "20");
    await panel().locator(".probability-hode h2").click();
    await t.page.keyboard.press("Control+z");
    await shows("P(X ≤ 3) = 0.171875");
    assert.equal(await field("n").inputValue(), "10");
  });

  it("lagrer panelet i dokumentet", async () => {
    await open();
    await choose("poisson");
    await enter("λ", "3");
    await enter("Øvre grense b", "4");
    await shows("P(X ≤ 4) = 0.815263");
    await t.until(async () => (await t.page.title()).includes("•"), "merket for ulagret");
    await t.rpc("test_set_dialog_path", { name: "sannsynlighet.skcas" });
    await t.page.keyboard.press("Control+s");
    await t.until(async () => (await t.page.title()) === "sannsynlighet – SkoleCAS", "lagringen");

    await t.page.getByRole("button", { name: "Arkiv" }).click();
    await t.page.getByRole("menuitem", { name: "Ny", exact: true }).click();
    // «Ny» går til CAS; sannsynlighetspanelet står med standardverdiene når det åpnes igjen.
    await open();
    await shows("P(X ≤ 7) = 0.945313");
    await t.page.keyboard.press("Control+o");
    await shows("P(X ≤ 4) = 0.815263");
    assert.equal(await field("λ").inputValue(), "3");
    assert.equal((await t.rpc("document_state")).dirty, false);
  });

  it("t-test: p-verdi, intervall og konklusjon", async () => {
    await open();
    await panel().getByRole("button", { name: "Hypotesetest", exact: true }).click();
    await field("μ₀ under H₀").fill("50");
    await field("Gjennomsnitt x̄").fill("52");
    await field("Standardavvik s").fill("sqrt(10)");
    await field("Antall n").fill("10");
    await panel().getByRole("button", { name: "Utfør testen" }).click();
    const p = panel().locator("[data-result=p]");
    await p.waitFor();
    assert.equal(await panel().locator("[data-result=statistic]").textContent(), "2");
    assert.equal(await panel().locator("[data-result=df]").textContent(), "9");
    // Referanse: numerisk integrasjon av t-tettheten med 9 frihetsgrader.
    assert.ok(Math.abs(Number(await p.textContent()) - 0.0765528) < 1e-6);
    assert.equal(await panel().locator("[data-result=interval]").textContent(), "[49.738, 54.262]");
    await panel().getByText("H₀ forkastes ikke på dette signifikansnivået.").waitFor();

    await panel().getByLabel("Alternativ hypotese").selectOption("greater");
    await panel().getByRole("button", { name: "Utfør testen" }).click();
    await panel().getByText("H₀ forkastes på dette signifikansnivået.").waitFor();

    await panel().getByLabel("Test", { exact: true }).selectOption("chiIndependence");
    await field("Krysstabell, én rad per linje").fill("10 20\n20 10");
    await panel().getByRole("button", { name: "Utfør testen" }).click();
    await panel().getByText("Det er en sammenheng mellom variablene").waitFor();
    assert.equal(await panel().locator("[data-result=statistic]").textContent(), "6.6667");
    assert.equal(await panel().locator(".probability-expected td").count(), 4);
    await t.until(async () => (await stored()).test.kind === "chiIndependence", "lagringen");
  });

  it("fordelingene virker som kommandoer i algebrafeltet", async () => {
    // Et rent tall uten navn blir et svar i raden, ikke et objekt (én flate, orkestratorens valg).
    const row = await t.casType("Binomial(10, 0.5, 3, true)");
    assert.equal(await t.casAnswer(row), "0.171875");
    assert.deepEqual(await t.objects(), [], "et rent tall er ikke et objekt");
    await t.type("q = InversNormal(0, 1, 0.975)");
    await t.type("f(x) = Normal(0, 1, x, false)");
    const all = await t.objects();
    assert.deepEqual(
      all.map((o) => o.kind),
      ["number", "function"],
    );
    assert.equal(all[0].decimalValue.text, "1.959963985");
    const norwegian = await t.rpc("cas_eval", {
      row: 1,
      text: "Binomisk(10, 0.5, 3, sann)",
      mode: "exact",
    });
    assert.equal(norwegian.row.output.text, "0.171875");
  });
});
