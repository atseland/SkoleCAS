import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start, VIEWPORT } from "./harness.mjs";

let t;

describe("CAS og kalkulator i nettleseren", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  // Hjelperne for CAS-flaten ligger i harness.mjs (t.cas*).
  const rows = () => t.casRows();
  const outputs = async () => (await rows()).map((r) => r.output?.text);
  const field = (row) => t.casField(row);
  const line = (row) => t.casLine(row);
  /** «Neste steg»-knappene under raden som er valgt, eller under inntastingen når den har tekst. */
  const mode = (name) =>
    t.page.getByRole("group", { name: /^Neste steg/ }).getByRole("button", { name, exact: true });
  /** Et valg under «Flere». */
  const more = async (name) => {
    await mode("Flere").click();
    await t.page
      .getByRole("menu", { name: "Flere" })
      .getByRole("menuitem", { name, exact: true })
      .click();
  };
  const expect = (wanted, what) =>
    t.until(async () => JSON.stringify(await outputs()) === JSON.stringify(wanted), what);
  const focused = () => t.page.evaluate(() => document.activeElement?.getAttribute("aria-label"));

  /** Skriv i en CAS-rad og trykk en tast. */
  const enter = (row, text, key = "Enter") => t.casEnter(row, text, key);

  it("regner ut CAS-rader, og $1 følger raden over", async () => {
    await t.app("2D");
    await enter(1, "1/3 + 1/4");
    await expect(["7/12"], "rad 1");
    await t.until(async () => (await focused()) === "CAS-inntasting for rad 2", "neste rad");
    await enter(2, "12$1");
    await expect(["7/12", "7"], "referansen");
    await line(2).locator("output math").first().waitFor();

    // Rad 1 redigeres, og rad 2 regnes ut på nytt.
    await enter(1, "√8");
    await expect(["2*sqrt(2)", "24*sqrt(2)"], "at rad 2 følger");

    // Tastaturet: piltaster bytter rad, Ctrl+Enter gir desimaltall, Alt+Enter beholder.
    await field(3).focus();
    await field(3).press("ArrowUp");
    assert.equal(await focused(), "CAS-inntasting for rad 2");
    await field(2).press("ArrowDown");
    assert.equal(await focused(), "CAS-inntasting for rad 3");
    await enter(3, "1/4", "Control+Enter");
    await expect(["2*sqrt(2)", "24*sqrt(2)", "0.25"], "desimaltallet");
    await enter(4, "2 + 2", "Alt+Enter");
    await expect(["2*sqrt(2)", "24*sqrt(2)", "0.25", "2 + 2"], "uregnet inntasting");

    // Radnummeret setter inn en referanse i den tomme raden.
    await t.page.getByRole("button", { name: "Sett inn $3" }).click();
    assert.equal(await field(5).inputValue(), "$3");

    await t.page.getByRole("button", { name: "Angre" }).click();
    await expect(["2*sqrt(2)", "24*sqrt(2)", "0.25"], "angringen");
  });

  it("merker raden «Definisjon» eller «Likning», uten forklaringstekst under svaret", async () => {
    await t.app("2D");
    const tag = (row) => line(row).locator(".cas-tag");
    await enter(1, "f(x) := 2x + 1");
    await tag(1).waitFor();
    assert.equal(await tag(1).innerText(), "Definisjon");
    await enter(2, "2x + 1 = 7");
    await tag(2).waitFor();
    assert.equal(await tag(2).innerText(), "Likning");
    await enter(3, "f(2)");
    await line(3).locator("output").waitFor();
    assert.equal(await tag(3).count(), 0, "et uttrykk får ingen lapp");
  });

  it("spør «Mente du:» for x, y og z, og husker valget gjennom lagring", async () => {
    await t.app("2D");
    const ask = (row) => line(row).getByRole("group", { name: "Mente du:" });
    await enter(1, "a = 3");
    await enter(2, "a + 1");
    // a er definert i rad 1: ingen spørsmål, raden er nektet med lenke til rad 1 og en knapp som
    // sjekker i stedet (R-a, Q10, brukerens valg 2026-12-09; Q13, brukerens valg 2026-12-09).
    await enter(3, "a = 5");
    await line(3)
      .getByText(/^a er definert i rad 1\./)
      .waitFor();
    await line(3).getByRole("button", { name: "Gå til rad 1" }).waitFor();
    assert.equal(await ask(3).count(), 0, "ingen valg når navnet er definert over");
    assert.equal(await line(3).locator("output").count(), 0, "den nektede raden gir ikke svar");
    await expect(["a = 3", "4", undefined], "den nektede raden endrer ikke a");
    await line(3).getByRole("button", { name: "Sjekk i stedet om a = 5", exact: true }).click();
    await line(3).locator("output").getByText("usann").first().waitFor();
    await expect(["a = 3", "4", "false"], "sjekken svarer usann og endrer ikke a");
    assert.equal((await rows())[2].input, "a == 5");
    // Q11 (brukerens valg 2026-12-09): `a = 3` med nytt a spør også. Til eleven har valgt, regnes
    // raden som definisjon (Q12), så radene under har a.
    await ask(1).waitFor();
    assert.equal((await line(1).locator(".cas-tag").innerText()).trim(), "Uklart");
    assert.equal((await rows())[0].interpretation?.reading, "ask");
    await ask(1).getByRole("button", { name: "Definer a = 3", exact: true }).click();
    await t.until(
      async () => (await rows())[0].interpretation?.reading === "definition",
      "a er definert",
    );
    assert.equal(await ask(1).count(), 0, "spørsmålet er besvart");
    await expect(["a = 3", "4", "false"], "valget endrer ikke svarene");

    await enter(4, "x = 5");
    await ask(4).waitFor();
    assert.equal((await line(4).locator(".cas-tag").innerText()).trim(), "Uklart");
    assert.equal(await line(4).getByText("usann").count(), 0, "uklar rad viser ikke «usann»");
    await ask(4).getByRole("button", { name: "Likning i x", exact: true }).click();
    await t.until(async () => (await rows())[3].interpretation?.reading === "equation", "likning");
    await line(4)
      .getByRole("button", { name: /^Likning/ })
      .click();
    await t.page.getByRole("menuitemradio", { name: "Definisjon", exact: true }).click();
    await t.until(async () => (await rows())[3].interpretation?.reading === "definition", "valget");
    assert.equal(await ask(4).count(), 0, "spørsmålet er besvart");
    assert.equal((await rows())[3].input, "x = 5", "inntastingen er uendret");
    await enter(5, "x + 1");
    await t.until(async () => (await outputs())[4] === "6", "x er definert");

    await t.rpc("test_set_dialog_path", { name: "tolkning.skcas" });
    await t.rpc("save", { saveAs: true });
    await t.rpc("new_document", {});
    await t.rpc("open", {});
    await t.until(async () => (await rows()).length === 5, "filen er åpnet");
    assert.equal((await rows())[3].interpretation?.reading, "definition");
    assert.deepEqual((await outputs()).slice(3), ["x := 5", "6"]);
  });

  // Q13 (2026-12-09): `==` skrevet for hånd er sjekken; `=` på en lukket likning er nektet.
  it("== svarer sann eller usann, og = på en lukket likning nektes med «Sjekk i stedet»", async () => {
    await t.app("2D");
    await enter(1, "a := 5");
    await enter(2, "a == 3");
    await line(2).locator("output").getByText("usann").first().waitFor();
    assert.equal((await rows())[1].inputDisplay, "a ≟ 3");
    await line(2).locator(".cas-input-set math").waitFor();
    assert.equal(
      await line(2).locator(".cas-tag").count(),
      0,
      "en avgjort sjekk har ikke lappen «Likning»",
    );
    await enter(3, "1/3 + 1/4 = 7/12");
    await line(3)
      .getByText(/^= definerer et navn eller løser en likning/)
      .waitFor();
    assert.equal(await line(3).locator("output").count(), 0, "den nektede raden gir ikke svar");
    await line(3)
      .getByRole("button", { name: "Sjekk i stedet om 1/3 + 1/4 = 7/12", exact: true })
      .click();
    await line(3).locator("output").getByText("sann").first().waitFor();
    assert.equal((await rows())[2].input, "1/3 + 1/4 == 7/12");
    assert.equal((await rows())[2].boolean, true);
    // Ett angresteg gir den nektede raden tilbake.
    await t.rpc("undo");
    await t.until(async () => (await rows())[2].input === "1/3 + 1/4 = 7/12", "angret");
  });

  it("lappen byttes mellom definisjon og likning, og kan nås med tastatur", async () => {
    await t.app("2D");
    await enter(1, "a = 3");
    await enter(2, "a + 1");
    // Raden spør først (Q11); eleven velger Definer, og lappen kan så byttes.
    await line(1)
      .getByRole("group", { name: "Mente du:" })
      .getByRole("button", { name: "Definer a = 3", exact: true })
      .click();
    await expect(["a = 3", "4"], "før byttet");
    const tag = line(1).getByRole("button", { name: /^Definisjon/ });
    assert.equal(await tag.getAttribute("aria-haspopup"), "menu");
    const box = await tag.boundingBox();
    assert.ok(box.width >= 24 && box.height >= 24, "trykkflate på minst 24 × 24");
    await tag.focus();
    await t.page.keyboard.press("Enter");
    await t.page.getByRole("menu", { name: "Hvordan raden leses" }).waitFor();
    await t.page.getByRole("menuitemradio", { name: "Likning", exact: true }).click();
    await t.until(async () => (await rows())[0].interpretation?.reading === "equation", "byttet");
    assert.equal((await line(1).locator(".cas-tag").innerText()).trim(), "Likning");
    await expect(["a == 3", "a + 1"], "a er ikke lenger definert");
    await line(1)
      .getByRole("button", { name: /^Likning/ })
      .click();
    await t.page.getByRole("menuitemradio", { name: "Definisjon", exact: true }).click();
    await expect(["a = 3", "4"], "tilbake til definisjon");
  });

  it("husker definisjoner, løser andregradslikningen og substituerer", async () => {
    await t.app("2D");
    await enter(1, "a := 5");
    await expect(["a = 5"], "definisjonen");
    await field(2).fill("x^2 - a x + 6 = 0");
    await mode("Løs").click();
    await expect(["a = 5", "x = 2 ∨ x = 3"], "løsningene");
    await line(2).locator("output math").first().waitFor();
    await enter(1, "a := 7");
    await expect(["a = 7", "x = 1 ∨ x = 6"], "at løsningene følger a");

    await enter(3, "x^2 + 1");
    // Funksjonen får navnet «f» i grafikken, og raden sier navnet.
    await expect(["a = 7", "x = 1 ∨ x = 6", "f(x) = x^2 + 1"], "uttrykket");
    // Markøren går videre når grensesnittet har fått svaret; først da flyttes den tilbake.
    await t.until(async () => (await focused()) === "CAS-inntasting for rad 4", "rad 4");
    await field(3).focus();
    await more("Substituer");
    const dialog = t.page.getByRole("dialog", { name: "Substituer" });
    await dialog.getByRole("textbox", { name: "Verdi" }).fill("3");
    await dialog.getByRole("textbox", { name: "Verdi" }).press("Enter");
    await expect(["a = 7", "x = 1 ∨ x = 6", "10"], "innsettingen");

    await enter(4, "x^x");
    // Svaret flytter markøren til rad 5; først da flyttes den tilbake.
    await t.until(async () => (await focused()) === "CAS-inntasting for rad 5", "rad 5");
    await field(4).focus();
    await mode("Integrer").waitFor();
    // Neste steg fører svaret på rad 4 videre i en ny rad.
    await mode("Integrer").click();
    await line(5)
      .getByText(/antiderivert/)
      .waitFor();
  });

  it("lager glidere av en CAS-rad bare når knappen i feilen trykkes", async () => {
    await t.app("2D");
    await enter(1, "q(x) := a x^2 + b");
    await expect(["q(x) = a*x^2 + b"], "definisjonen");
    await line(1)
      .getByRole("button", { name: /Vis i grafikk/ })
      .click();
    const button = t.page.locator("#cas-error-1").getByRole("button", { name: "Lag glidere a, b" });
    await button.waitFor();
    assert.equal((await t.objects()).length, 0);
    await button.click();
    await t.until(
      async () => (await t.objects()).map((o) => o.name).join(",") === "q,a,b",
      "funksjonen og gliderne",
    );
  });

  it("en rad med navn som mangler, spør med «Lag glidere» uten at øyet trykkes (S1)", async () => {
    await t.app("2D");
    await enter(1, "q(x) := a x^2 + b");
    await expect(["q(x) = a*x^2 + b"], "definisjonen");
    assert.equal((await t.objects()).length, 0);
    await line(1).getByRole("button", { name: "Lag glidere a, b" }).click();
    await t.until(
      async () => (await t.objects()).map((o) => o.name).join(",") === "q,a,b",
      "funksjonen og gliderne",
    );
    await t.until(
      async () =>
        (await line(1)
          .getByRole("button", { name: /Lag glidere/ })
          .count()) === 0,
      "knappen er borte",
    );
  });

  it("hjelperne for CAS-flaten: glidere fra øyet, og en avvist inntasting", async () => {
    assert.equal(await t.casTypeWithSliders("q(x) := a x^2 + b"), "Lag glidere a, b");
    await t.until(
      async () => (await t.objects()).map((o) => o.name).join(",") === "q,a,b",
      "funksjonen og gliderne",
    );
    // Hver glider har sin egen rad (0R, R1), så neste rad er 4.
    assert.equal(await t.casType("1 +", { rejected: true }), 4);
    await t.casError(4).waitFor();
    assert.equal((await rows()).length, 3);
  });

  it("lager glidere av en CAS-rad med Skift+Enter, fra avkrysningsboksen og fra feltet", async () => {
    await t.app("2D");
    await enter(1, "q(x) := a x^2 + b");
    await expect(["q(x) = a*x^2 + b"], "definisjonen");
    // Enter lager ingen glidere (S1); raden spør med knappen og sier hvilken tast som trykker den.
    assert.equal((await t.objects()).length, 0);
    await line(1).getByRole("button", { name: "Lag glidere a, b" }).waitFor();
    await line(1).getByText("eller trykk Skift+Enter i feltet").waitFor();
    const box = line(1).getByRole("button", { name: /Vis i grafikk/ });
    // Fra feltet: raden vises, og gliderne lages.
    await field(1).focus();
    await field(1).press("Shift+Enter");
    await t.until(
      async () => (await t.objects()).map((o) => o.name).join(",") === "q,a,b",
      "funksjonen og gliderne",
    );
    // Én angring tar bort funksjonen og gliderne; boksen følger.
    await t.page.getByRole("button", { name: "Angre" }).click();
    await t.until(async () => (await t.objects()).length === 0, "angringen");
    await t.until(
      async () => (await box.getAttribute("aria-pressed")) === "false",
      "knappen følger angringen",
    );
    // Fra avkrysningsboksen: øyet spør med feilkortet, og Skift+Enter svarer der.
    await box.click();
    const alert = t.page.locator("#cas-error-1");
    await alert.getByText("eller trykk Skift+Enter i feltet").waitFor();
    assert.equal((await t.objects()).length, 0);
    await box.focus();
    await box.press("Shift+Enter");
    await t.until(
      async () => (await t.objects()).map((o) => o.name).join(",") === "q,a,b",
      "funksjonen og gliderne fra boksen",
    );
  });

  // Med en rad per objekt (0R) har nesten alle navn en rad. Punktene et verktøy lager («Nye
  // punkter» under raden), har ingen egen rad, og en rad som bruker dem, merkes «Fra figuren» (B1).
  it("merker CAS-svar som bruker punkter fra figuren, også når punktet flyttes", async () => {
    await t.app("2D");
    assert.equal(await t.casConstruct("Sirkel", [0, 0], [2, 0]), 1, "raden fra sirkelverktøyet");
    await enter(2, "Avstand(A, B)");
    const second = (wanted, what) => t.until(async () => (await outputs())[1] === wanted, what);
    await second("2", "avstanden");
    await line(2)
      .getByText(/^Fra figuren:/)
      .waitFor();
    const marked = async (row) => (await rows())[row - 1].fromFigure?.message;
    assert.equal(await marked(2), "Fra figuren: A, B");
    // Rad 1 eier punktene og merkes ikke.
    assert.equal(await marked(1), undefined);
    // Flyttes punktet, følger svaret.
    await t.rpc("move_point", { id: (await t.named("B")).id, x: 3, y: 0, unitsPerPx: 0.02 });
    await second("3", "etter flyttingen");
    // Skjermleseren får merket sammen med svaret.
    await enter(3, "$2 + 1");
    await t.until(
      async () =>
        /Rad 3: 4.*Fra figuren/.test(await t.page.locator("[data-announcer]").textContent()),
      "kunngjøringen",
    );
    assert.equal(await marked(3), "Fra figuren: A, B");
    // Utskriften har merket også, på hver rad som har det.
    await t.menu("Skriv ut …");
    const view = t.dialog("Utskrift");
    await view.locator(".cas-figure").first().waitFor();
    const wanted = (await rows()).filter((r) => r.fromFigure).length;
    assert.equal(wanted, 2, "rad 2 og raden som arver");
    assert.equal(await view.locator(".cas-figure").count(), wanted);
    await t.page.keyboard.press("Escape");
    await t.closed(view);
  });

  it("viser en funksjon i grafikken med en gang, og den følger raden", async () => {
    await t.app("2D");
    await enter(1, "p(x) := x^2 - 1");
    await expect(["p(x) = x^2 - 1"], "definisjonen");
    // Uten at eleven trykker vis.
    await t.until(async () => (await t.named("p"))?.text === "p(x) = x^2 - 1", "objektet");
    const eye = t.casEye(1);
    assert.equal(await eye.getAttribute("aria-pressed"), "true");
    await enter(1, "p(x) := x^2 - 4");
    await t.until(async () => (await t.named("p")).text === "p(x) = x^2 - 4", "at objektet følger");
    // Øyet skjuler den, og valget huskes når raden endres.
    await t.casShow(1, false);
    await t.until(async () => (await t.objects()).length === 0, "at objektet fjernes");
    await enter(1, "p(x) := x^2 - 5");
    await expect(["p(x) = x^2 - 5"], "den endrede definisjonen");
    assert.equal((await t.objects()).length, 0);
    assert.equal(await eye.getAttribute("aria-pressed"), "false");
    await eye.click();
    await t.until(
      async () => (await t.named("p"))?.text === "p(x) = x^2 - 5",
      "at den vises igjen",
    );
  });

  it("lar en derivert funksjon følge glideren", async () => {
    await t.typeWithSliders("f(x) = a x^2");
    await t.type("g(x) = Derivative(f)");
    const g = () => t.named("g");
    assert.equal((await g()).exactValue.text, "2*x");
    await t.page.getByRole("slider", { name: "Glider a" }).fill("3");
    await t.until(async () => (await g()).exactValue.text === "6*x", "at g følger glideren");
    const viewport = VIEWPORT;
    const list = await t.rpc("draw_list", { view: "graphics", viewport });
    const id = (await g()).id;
    const [x, y] = list.items.find((i) => i.object === id).points[0];
    assert.ok(Math.abs(y - 6 * x) < 1e-9);

    // Endres rad 1, endres f, og g under den følger (R-c, brukerens valg 2026-12-09, Q10).
    await t.casEnter(1, "f(x) = a x^3");
    await t.until(async () => (await g()).exactValue.text === "9*x^2", "at g følger f");

    // Eksakt er standard; Numerisk er dekket av testen for Neste steg.
    await t.type("Løs(x^2 = 4)");
    await t.type("√8");
    const answers = (await t.casRows()).slice(-2).map((r) => r.output?.text);
    assert.deepEqual(answers, ["x = -2 ∨ x = 2", "2*sqrt(2)"]);
  });

  it("regner eksakt i kalkulatoren", async () => {
    await t.app("Kalkulator");
    const input = t.page.getByRole("combobox", { name: "Regnestykke" });
    const answers = () => t.page.locator(".calc-row output");
    /** En tast sendes først når det er avgjort om forslagslisten er framme og tar den. */
    const press = async (key) => {
      await t.idle();
      await input.press(key);
    };
    const answer = async (n, kind = "exact") => {
      await answers().nth(n).waitFor();
      return answers().nth(n).getAttribute(`data-${kind}`);
    };
    await input.fill("1/3+1/4");
    await press("Enter");
    assert.equal(await answer(0), "7/12");
    assert.equal(await answer(0, "decimal"), "0.5833333333");

    // En regneoperasjon først fortsetter fra forrige svar.
    await input.pressSequentially("*");
    assert.equal(await input.inputValue(), "ans*");
    await input.pressSequentially("12");
    await press("Enter");
    assert.equal(await answer(1), "7");

    await t.page.getByRole("button", { name: "Grader", exact: true }).click();
    await input.fill("sin(30) + nCr(5, 2) + 3!");
    await press("Enter");
    assert.equal(await answer(2), "33/2");

    // Piltastene henter tidligere inntastinger; Ctrl+Enter veksler til desimaltall.
    await press("ArrowUp");
    await press("ArrowUp");
    assert.equal(await input.inputValue(), "ans*12");
    await press("Escape");
    await press("Control+Enter");
    await t.page.getByRole("button", { name: "Desimaltall", exact: true, pressed: true }).waitFor();

    await input.fill("1/0");
    await press("Enter");
    await t.page.getByRole("alert").waitFor();
    assert.equal(await answers().count(), 3);
    // Et svar med vilkår hentes frem av `ans` slik det står, og en utregning med det avslås.
    await input.fill("Løs(sqrt(x) = a)");
    await press("Enter");
    assert.equal(await answer(3), "{x = a^2 når a ≥ 0}");
    await input.fill("ans");
    await press("Enter");
    assert.equal(await answer(4), "{x = a^2 når a ≥ 0}");
    await input.fill("sqrt(ans)");
    await press("Enter");
    await t.page
      .getByRole("alert")
      .getByText(/«ans» gjelder bare med et vilkår/)
      .waitFor();

    // Bare vinkelenheten hører til dokumentet; utregningene lagres ikke.
    assert.equal((await t.rpc("view_state")).settings.angleUnit, "degrees");
    await t.page.getByRole("button", { name: "Radianer", exact: true }).click();
    await t.page.getByRole("button", { name: "Radianer", exact: true, pressed: true }).waitFor();
    assert.equal((await t.rpc("view_state")).settings.angleUnit, "standard");
  });

  // Solid 2-grunnlaget S7: historikken ruller til det nye svaret, ikke til forrige bunn.
  it("ruller kalkulatorens historikk ned til det nyeste svaret", async () => {
    // Nok historikk til at listen ruller, hentet når panelet først vises.
    for (let i = 1; i <= 30; i++) await t.rpc("calc_run", { text: `${i} + 1` });
    await t.app("Kalkulator");
    const input = t.page.getByRole("combobox", { name: "Regnestykke" });
    const log = t.page.locator(".kalk-historikk");
    await t.until(async () => (await t.page.locator(".calc-row").count()) === 30, "historikken");
    assert.ok(await log.evaluate((el) => el.scrollHeight > el.clientHeight + 100), "listen ruller");
    await input.fill("100 + 1");
    await t.idle();
    await input.press("Enter");
    await t.until(async () => (await t.page.locator(".calc-row").count()) === 31, "det nye svaret");
    const gap = await log.evaluate((el) => el.scrollHeight - el.scrollTop - el.clientHeight);
    assert.ok(gap < 2, `listen står ${gap} px over bunnen`);
  });

  it("viser en delt forskrift med krøllparentes, og f(a) velger biten", async () => {
    await t.app("2D");
    await enter(1, "f(x) := x^2 - 1, x < -1; 1 - x^2, -1 <= x < 1; x^2 - 1, x >= 1");
    await t.until(
      async () => (await rows()).length >= 1 && (await rows())[0].status === "ok",
      "rad 1",
    );
    const shown = line(1).locator("output math");
    await shown.first().waitFor();
    // Tre biter står under hverandre i en tabell med krøllparentes foran.
    assert.ok((await shown.first().locator("mtable").count()) > 0);
    assert.ok((await shown.first().textContent()).includes("{"));
    await enter(2, "f(0)");
    await t.until(async () => (await outputs())[1] === "1", "bit to");
  });

  it("viser et likningssett med klamme og betingelsen for parameteren", async () => {
    await t.app("2D");
    await enter(1, "Løs(a x + y = 2, x - y = 0; x, y)");
    await t.until(
      async () => (await rows()).length >= 1 && (await rows())[0].status === "ok",
      "rad 1",
    );
    const set = line(1).locator(".cas-input-set math");
    await set.first().waitFor();
    const shown = await set.first().textContent();
    assert.ok(shown.includes("ax+y=2") || shown.includes("a x+y=2"), shown);
    assert.ok((await set.first().locator("mtable").count()) > 0);
    assert.equal(
      (await outputs())[0],
      "{{x = 2/(a + 1), y = 2/(a + 1)} når a ≠ -1, {} når a = -1}",
    );
    // Nullraden `0 = 2 − a` gir to tilfeller; den frie ukjente uttrykkes ved den andre.
    await enter(2, "Løs(x + y = 2, x + y = a; x, y)");
    await t.until(
      async () => (await rows()).length >= 2 && (await rows())[1].status === "ok",
      "rad 2",
    );
    assert.equal((await outputs())[1], "{x = 2 - y når a = 2, {} når a ≠ 2}");
    // Én likning med parameter har samme tilfeller; alle x når a = 0.
    await enter(3, "Løs(a x = a; x)");
    await t.until(
      async () => (await rows()).length >= 3 && (await rows())[2].status === "ok",
      "rad 3 (a x = a)",
    );
    assert.equal((await outputs())[2], "{x = 1 når a ≠ 0, x ∈ ℝ når a = 0}");
    // Flere parametre: det generelle svaret med betingelser, ikke full drøfting.
    await enter(4, "Løs(p V = n R T; T)");
    await t.until(
      async () => (await rows()).length >= 4 && (await rows())[3].status === "ok",
      "rad 4",
    );
    assert.equal((await outputs())[3], "{T = p*V/(n*R) når n ≠ 0 og R ≠ 0}");
    // Felles betingelse står én gang på egen linje under svaret; ulike betingelser blir stående.
    const condition = (row) => line(row).locator(".result-condition annotation");
    assert.equal(await condition(1).count(), 0);
    const below = await condition(4).first().textContent();
    assert.ok(below.includes("gjelder når") && below.includes("n \\neq 0"), below);
    assert.ok(
      !(await line(4).locator("output .result-line annotation").first().textContent()).includes(
        "når",
      ),
    );
    // En enkelt likning har ingen klamme.
    await enter(5, "Løs(x^2 = 4)");
    await t.until(
      async () => (await rows()).length >= 5 && (await rows())[4].status === "ok",
      "rad 5",
    );
    assert.equal(await line(5).locator(".cas-input-set").count(), 0);
    await enter(6, "Løs(E = 1/2 m v^2; v)");
    await t.until(
      async () => (await rows()).length >= 6 && (await rows())[5].status === "ok",
      "rad 6",
    );
    assert.ok((await condition(6).first().textContent()).includes("m \\neq 0"));
  });

  it("Numerisk under Neste steg legger desimalformen i en ny rad og lar raden og svaret stå", async () => {
    await t.app("2D");
    await enter(1, "1/3 + 1/4");
    await expect(["7/12"], "rad 1");
    await t.casMenuItem(1, "Numerisk ≈");
    await t.until(
      async () => (await rows()).length === 2 && (await rows())[1].status === "ok",
      "desimalrad",
    );
    const [first, second] = await rows();
    assert.equal(first.output.text, "7/12");
    assert.equal(first.mode, "exact");
    assert.equal(second.input, "$1");
    assert.equal(second.mode, "numeric");
  });

  it("sirkelverktøyet i grafikken gir én rad som eier sirkelen, og slettes raden, går sirkelen", async () => {
    await t.app("2D");
    // Kolonnen i CAS har de seks kjerneverktøyene fra Geometri (resten: se cas-tools.test.mjs).
    const column = t.page.getByRole("toolbar", { name: "Konstruksjonsverktøy" });
    assert.deepEqual((await column.getByRole("button").allTextContents()).slice(0, 6), [
      "Flytt",
      "Punkt",
      "Linjestykke",
      "Mangekant",
      "Sirkel",
      "Vinkel",
    ]);
    assert.equal(await t.casConstruct("Sirkel", [0, 0], [2, 0]), 1, "raden fra sirkelverktøyet");
    const [row] = await rows();
    // Verktøyrader skrives med `:=`, så de leses inn igjen som definisjon (V3 i en-flate.md).
    assert.equal(row.input, "c := Sirkel(A, B)");
    assert.ok(row.shown, "raden viser sirkelen");
    assert.deepEqual((await t.objects()).map((o) => o.name).sort(), ["A", "B", "c"]);
    // Punktene som ble klikket inn, står under raden.
    assert.match(row.newPoints?.message ?? "", /^Nye punkter: A = \(.+\), B = \(.+\)$/);
    // Raden svarer med likningen til sirkelen, uten merkelapp. Sentrum (0, 0) og radius 2.
    assert.equal(row.figure, true);
    assert.equal(row.result[0].value.text, "x^2 + y^2 = 4");
    await line(1).locator(".svar output").waitFor();
    assert.equal(await line(1).locator(".cas-tag").count(), 0);
    await line(1)
      .locator(".cas-new-points")
      .getByText(/^Nye punkter:/)
      .waitFor();

    await t.page.getByRole("button", { name: "Slett rad 1" }).click();
    await t.until(async () => (await rows()).length === 0, "raden er borte");
    await t.until(async () => (await t.objects()).length === 0, "sirkelen og punktene er borte");
  });

  it("Slett er synlig på alle lagrede rader, også med uferdig redigering", async () => {
    await t.casTypeAll("1 + 1", "2 + 2");
    assert.equal(await t.casAnswer(2), "4");
    await expect(["2", "4"], "to rader");
    await field(1).fill("3 + 3");
    await t.page.getByRole("button", { name: "Slett rad 1" }).click();
    await t.until(async () => (await rows()).length === 1, "én rad igjen");
    assert.deepEqual(await outputs(), ["4"]);
  });

  it("neste steg på en tidligere rad flytter ikke utkastet i inntastingen til den nye raden", async () => {
    await t.app("2D");
    await enter(1, "x^2 - 4");
    await t.until(async () => (await rows()).length === 1, "rad 1");
    await field(2).fill("1 +");
    await field(1).focus();
    await more("Eksakt =");
    await t.until(async () => (await rows()).length === 2, "rad 2");
    await t.until(
      async () => (await field(3).inputValue()) === "1 +",
      "utkastet står i inntastingen",
    );
    assert.equal((await rows())[1].input, "$1");
  });

  it("S⇔D bytter svaret mellom eksakt og desimal, og angre virker", async () => {
    await t.app("2D");
    // Tre desimaler, så ≈ 11,211 er svaret i desimalform.
    const before = (await t.rpc("view_state")).settings;
    await t.rpc("set_settings", {
      settings: { ...before, rounding: { mode: "decimals", digits: 3 } },
    });
    for (const text of ["A = (0, 0)", "B = (4, 0)", "C = (2, 3)", "T = Mangekant(A, B, C)"]) {
      await t.rpc("eval_input", { text });
    }
    await enter(1, "Omkrets(T)");
    await t.until(async () => (await rows()).length === 1, "rad 1");
    const flip = line(1).getByRole("button", { name: "Bytt mellom eksakt og desimal (rad 1)" });
    await flip.waitFor();
    const answer = async () => (await rows())[0].result[0];
    assert.equal((await answer()).sign, "equals");
    assert.match((await answer()).value.text, /sqrt\(13\)/);
    // Raden blir ikke høyere av knappen.
    const height = () => line(1).evaluate((el) => el.getBoundingClientRect().height);
    const withButton = await height();
    const button = line(1).locator(".cas-flip");
    await button.evaluate((el) => (el.style.display = "none"));
    assert.equal(withButton, await height(), "knappen gjør ikke raden høyere");
    await button.evaluate((el) => (el.style.display = ""));

    await flip.click();
    await t.until(async () => (await answer()).value.text === "11.211", "desimalformen");
    assert.equal((await answer()).sign, "approx");
    await line(1).locator("output math").first().waitFor();
    assert.match(await line(1).locator("output").innerText(), /11[.,]211/);

    await t.rpc("undo");
    await t.until(async () => /sqrt\(13\)/.test((await answer()).value.text), "angret til eksakt");

    // Dokumentets svarform er desimal: raden står som desimaltall, og knappen bytter til eksakt.
    const { settings } = await t.rpc("view_state");
    await t.rpc("set_settings", { settings: { ...settings, answerForm: "decimal" } });
    await t.until(async () => (await answer()).sign === "approx", "dokumentet i desimalform");
    await flip.click();
    await t.until(async () => /sqrt\(13\)/.test((await answer()).value.text), "eksakt via knappen");

    // Et svar som er likt i begge former har ingen knapp, og et tall uten navn har ikke øye.
    await enter(2, "6");
    await t.until(async () => (await rows()).length === 2, "rad 2");
    assert.equal(
      await line(2)
        .getByRole("button", { name: /^Bytt mellom/ })
        .count(),
      0,
    );
    assert.equal(await line(2).locator(".cas-eye").count(), 0, "tallsvar har ikke øye");
  });
});
