import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { BROWSER, start } from "./harness.mjs";

let t;

/** WebKit oppgir pekeren i hele piksler, så der treffer et klikk opptil halvannen piksel unna. */
const WHOLE_PIXELS = BROWSER === "webkit";
const SLACK = WHOLE_PIXELS ? 1.5 / 60 : 0.005;

describe("SkoleCAS i nettleseren", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  /** Feilkortet under CAS-inntastingen nederst (der knappen som lager glidere står). */
  const composerError = () => t.page.locator('#panel-cas .komponist [id^="cas-error-"]');

  const summary = async () =>
    (await t.objects()).map((o) => [o.name, o.kind, o.text, o.decimalValue?.text, o.visible]);

  it("tegner funksjoner, likninger og kurver som skrives inn", async () => {
    await t.type("f(x) = x^2 - 2");
    await t.type("y = 2x + 1");
    await t.type("x^2 + y^2 = 4");
    await t.type("Kurve(3cos(t), sin(t), t, 0, 2π)");
    const all = await t.objects();
    assert.deepEqual(
      all.map((o) => o.kind),
      // En andregradslikning er et kjeglesnitt.
      ["function", "equation", "conic", "curve"],
    );
    for (const o of all) assert.ok((await t.drawn(o.id)).length > 0, o.text);
    assert.equal(await t.page.locator(".cas-row").count(), 4);

    // CAS godtar `g(x) = Q(x)` med Q som ukjent funksjon; feilen kommer når raden skal tegnes.
    const row = await t.casType("g(x) = Q(x)");
    await t.casEye(row).click();
    await t.casError(row).getByText("Ukjent funksjon «Q».").waitFor();
  });

  // Venter på glider-raden (docs/en-flate.md, brukerens valg 2026-12-09): glidere fra «Lag glidere»
  // i CAS får ingen rad og dermed ingen glider å dra, når Utforsk er borte.
  it("lager glidere for frie parametre, og grafen følger dem", { todo: true }, async () => {
    await t.typeWithSliders("f(x) = a x + b");
    assert.deepEqual(
      (await t.objects()).map((o) => o.text),
      ["f(x) = a*x + b", "a = 1", "b = 1"],
    );
    await t.page.getByRole("slider", { name: "Glider a" }).fill("2");
    await t.until(async () => (await t.named("a")).slider.value === 2, "glideren");
    const [line] = await t.drawn((await t.named("f")).id);
    const [x, y] = line.points[0];
    assert.ok(Math.abs(y - (2 * x + 1)) < 1e-9);
  });

  // Venter på Å4 (glidere ved Enter, docs/en-flate.md): CAS godtar `f(x) = a x^2 + b` symbolsk, og
  // «Lag glidere» kommer foreløpig fra øyet (dekket i cas.test.mjs). Feilen i feltet med Skift+Enter
  // fantes bare i Utforsk.
  it("avviser navn som ikke er definert, og lager glidere bare når eleven ber om det", { todo: true }, async () => {
    const field = t.field();
    await field.fill("f(x) = a x^2 + b");
    await t.idle();
    // Uten feil gjør Skift+Enter det Enter gjør: inntastingen avvises, ingenting lages.
    await field.press("Shift+Enter");
    const alert = composerError();
    await alert.getByText("a, b er ikke definert.").waitFor();
    // Teksten blir stående, og ingenting er laget.
    assert.equal(await field.inputValue(), "f(x) = a x^2 + b");
    assert.equal((await t.objects()).length, 0);
    // Tasten står i feilen, og knappen forteller om den.
    await alert.getByText("eller trykk Skift+Enter i feltet").waitFor();
    const button = alert.getByRole("button", { name: "Lag glidere a, b" });
    assert.equal(await button.getAttribute("aria-keyshortcuts"), "Shift+Enter");
    // Skift+Enter i feltet lager gliderne uten at markøren forlater det.
    await field.press("Shift+Enter");
    await t.until(async () => (await field.inputValue()) === "", "tasten sendte inntastingen");
    assert.equal(await field.evaluate((el) => el === document.activeElement), true);
    assert.deepEqual(
      (await t.objects()).map((o) => o.text),
      ["f(x) = a*x^2 + b", "a = 1", "b = 1"],
    );
    // Ett angresteg tar bort både funksjonen og gliderne.
    await t.rpc("undo");
    assert.equal((await t.objects()).length, 0);
  });

  // WebKit på macOS hopper over knapper med Tab som standard (som Safari); der er hurtigtasten
  // veien til glidere, og her sjekkes bare at knappen kan nås der Tab tar knapper.
  // Venter på Å4, som testen over.
  it("når knappen i feilen med Skift+Tab, og lager glidere med Enter", { skip: BROWSER === "webkit", todo: true }, async () => {
    const field = t.field();
    await field.fill("f(x) = a x^2 + b");
    await t.idle();
    await field.press("Enter");
    const alert = composerError();
    await alert.getByText("a, b er ikke definert.").waitFor();
    await field.press("Shift+Tab");
    const button = alert.getByRole("button", { name: "Lag glidere a, b" });
    assert.equal(await button.evaluate((el) => el === document.activeElement), true);
    await t.page.keyboard.press("Enter");
    await t.until(async () => (await field.inputValue()) === "", "knappen sendte inntastingen");
    assert.equal((await t.objects()).length, 3);
  });

  // Venter på Å4, som testene over.
  it("Skift+Enter virker ikke etter at teksten er endret, og gjelder den nye feilen", { todo: true }, async () => {
    const field = t.field();
    await field.fill("f(x) = a x");
    await t.idle();
    await field.press("Enter");
    const alert = composerError();
    await alert.getByText("a er ikke definert.").waitFor();
    // Feilen gjaldt teksten slik den stod; endres den, er knappen borte, og tasten er vanlig Enter.
    await field.fill("f(x) = a x + b");
    await alert.waitFor({ state: "detached" });
    await t.idle();
    await field.press("Shift+Enter");
    await alert.getByText("a, b er ikke definert.").waitFor();
    assert.equal((await t.objects()).length, 0);
    await field.press("Shift+Enter");
    await t.until(async () => (await t.objects()).length === 3, "begge gliderne");
  });

  it("lager glidere med knappen også når verktøyene er valgt", async () => {
    await t.show("Verktøy");
    const label = await t.typeWithSliders("g(x) = c x + d");
    assert.equal(label, "Lag glidere c, d");
    assert.deepEqual((await t.objects()).map((o) => o.name), ["g", "c", "d"]);
  });

  // Venter på Å4: en redigert rad som trenger glidere, godtas symbolsk i CAS.
  it("avviser en redefinisjon som trenger glidere, og lar raden stå", { todo: true }, async () => {
    await t.type("f(x) = x^2");
    // I CAS redigeres raden i sitt eget felt.
    const edit = t.casField(1);
    await edit.fill("f(x) = a x^2");
    await edit.press("Enter");
    const button = t.page.getByRole("button", { name: "Lag glider a" });
    await button.waitFor();
    assert.deepEqual((await t.objects()).map((o) => o.text), ["f(x) = x^2"]);
    await button.click();
    await t.until(
      async () => (await t.objects()).map((o) => o.text).join("|") === "f(x) = a*x^2|a = 1",
      "redefinisjonen med glideren",
    );
  });

  // Venter på Å4, som testen over.
  it("lager glidere med Skift+Enter når en rad redigeres", { todo: true }, async () => {
    await t.type("f(x) = x^2");
    const edit = t.casField(1);
    await edit.fill("f(x) = a x^2 + b");
    // Uten feil er Skift+Enter vanlig Enter.
    await edit.press("Shift+Enter");
    await t.page.getByText("eller trykk Skift+Enter i feltet").waitFor();
    assert.deepEqual((await t.objects()).map((o) => o.text), ["f(x) = x^2"]);
    await edit.press("Shift+Enter");
    await t.until(
      async () => (await t.objects()).map((o) => o.text).join("|") === "f(x) = a*x^2 + b|a = 1|b = 1",
      "redefinisjonen med gliderne",
    );
    // Ett angresteg tar tilbake redefinisjonen og fjerner gliderne.
    await t.rpc("undo");
    assert.deepEqual((await t.objects()).map((o) => o.text), ["f(x) = x^2"]);
  });

  // Venter på R5 (0R, orkestratorens valg i docs/en-flate.md): Mangekant-verktøyet i CAS lager
  // foreløpig bare hjørnene og mangekanten (4 objekter), ikke sidene.
  it("bygger en trekant med verktøyene", { todo: true }, async () => {
    await t.show("Verktøy");
    await t.tool("Mangekant");
    for (const [x, y] of [[0, 0], [3, 0], [0, 2]]) await t.click(x, y);
    assert.equal((await t.objects()).length, 0, "klikkene venter");
    // Gummistrikken følger pekeren: nær førstepunktet vises mangekanten som vil bli laget.
    const near = await t.screen(0.02, 0.02);
    // Bare svaret for det siste pekerstedet teller, ikke et underveis.
    const preview = t.page.waitForResponse((r) => {
      const { command, args } = JSON.parse(r.request().postData() ?? "{}");
      return command === "tool_preview" && Math.hypot(args.x - 0.02, args.y - 0.02) < SLACK;
    });
    await t.page.mouse.move(...near, { steps: 3 });
    const { ok } = await (await preview).json();
    assert.ok(ok.items.some((i) => i.type === "polygon" || i.type === "polyline"));
    await t.click(0, 0);
    await t.until(async () => (await t.objects()).length === 7, "trekanten");
    const kinds = (await t.objects()).map((o) => o.kind);
    assert.deepEqual(kinds, ["point", "point", "point", "polygon", "segment", "segment", "segment"]);
    assert.equal((await t.named("trekant1")).decimalValue.text, "3");

    // Escape avbryter et påbegynt verktøy; neste Escape går tilbake til «Flytt».
    await t.tool("Linjestykke");
    await t.click(4, 1);
    await t.page.keyboard.press("Escape");
    await t.idle();
    await t.click(4, 2);
    assert.equal((await t.objects()).length, 7);
    await t.page.keyboard.press("Escape");
    await t.page.keyboard.press("Escape");
    await t.page.getByRole("button", { name: "Flytt", exact: true, pressed: true }).waitFor();
  });

  it("spør om tallet et verktøy trenger", async () => {
    await t.show("Verktøy");
    await t.tool("Sirkel med radius");
    await t.click(1, 1);
    const dialog = t.page.getByRole("dialog", { name: "Sirkel med radius" });
    await dialog.getByRole("textbox").fill("2");
    await dialog.getByRole("button", { name: "Bruk" }).click();
    await t.until(async () => (await t.objects()).some((o) => o.kind === "circle"), "sirkelen");
    const equation = (await t.named("c")).decimalValue.text;
    if (!WHOLE_PIXELS) return assert.equal(equation, "(x - 1)^2 + (y - 1)^2 = 4");
    const found = /^\(x - ([\d.]+)\)\^2 \+ \(y - ([\d.]+)\)\^2 = 4$/.exec(equation);
    assert.ok(found, equation);
    for (const centre of found.slice(1)) assert.ok(Math.abs(centre - 1) < SLACK, equation);
  });

  it("drar punkter og figurer, og funksjoner av punktet følger med", async () => {
    await t.type("A = (1, 1)");
    await t.type("B = (3, 1)");
    await t.type("f(x) = x(A)*x");
    await t.type("s_1 = Linjestykke(A, B)");
    const f = (await t.named("f")).id;
    await t.drag([1, 1], [-2, 2]);
    await t.until(async () => (await t.named("A")).text === "A = (-2, 2)", "at A flyttes");
    const [line] = await t.drawn(f);
    const [x, y] = line.points[0];
    assert.ok(Math.abs(y - -2 * x) < 1e-9);

    // Hele dragingen er ett angresteg.
    await t.page.getByRole("button", { name: "Angre" }).click();
    await t.until(async () => (await t.named("A")).text === "A = (1, 1)", "angringen");

    await t.drag([2, 1], [2, -1]);
    await t.until(async () => (await t.named("B")).text === "B = (3, -1)", "linjestykket");
    assert.equal((await t.named("A")).text, "A = (1, -1)");
  });

  // Venter på glider-raden: gliderne fra «Lag glidere» har ingen kontroll i CAS (se over).
  it("lager punkter fra forslagene, og de følger glideren", { todo: true }, async () => {
    await t.typeWithSliders("f(x) = x^2 - k");
    await t.page.getByRole("slider", { name: "Glider k" }).fill("4");
    await t.until(async () => (await t.named("k")).slider.value === 4, "glideren");
    /** Forslaget velges i Analyser-menyen på funksjonsraden. */
    const suggest = (name) => t.analyse("f", name);
    await suggest("Nullpunkter");
    await t.until(async () => (await t.objects()).length === 4, "nullpunktene");
    assert.equal((await t.named("A")).decimalValue.text, "(-2, 0)");
    assert.equal((await t.named("B")).decimalValue.text, "(2, 0)");
    await suggest("Topp- og bunnpunkt");
    // Forslagene tegnes på nytt når innholdet er endret.
    await t.idle();
    await suggest("Skjæring med y-aksen");
    await t.type("g(x) = x + 2");
    await suggest("Skjæring mellom to grafer");
    await t.until(async () => (await t.objects()).length === 9, "skjæringspunktene");
    await t.page.getByRole("slider", { name: "Glider k" }).fill("1");
    await t.until(async () => (await t.named("A")).decimalValue.text === "(-1, 0)", "at A følger");
  });

  it("lagrer, lukker og åpner et dokument uten å miste noe", async () => {
    await t.show("Verktøy");
    await t.tool("Mangekant");
    for (const [x, y] of [[0, 0], [3, 0], [0, 2], [0, 0]]) await t.click(x, y);
    // Hvor mange objekter trekanten gir, avhenger av R5 (sider og hjørner, se testen over).
    await t.until(async () => (await t.objects()).some((o) => o.kind === "polygon"), "trekanten");
    await t.show("CAS");
    // Uten glidere: en udefinert a står uregnet i CAS og blir ikke noe objekt (Å4).
    await t.type("f(x) = 2 x^2 + y(C)");
    await t.type("L = {(1, 1), (2, 3)}");
    const before = await summary();
    const rows = (await t.casRows()).length;
    await t.until(async () => (await t.page.title()).includes("•"), "merket for ulagret");

    // Avbrutt filvelger skriver ingenting.
    await t.page.keyboard.press("Control+s");
    await t.idle();
    assert.equal((await t.rpc("document_state")).dirty, true);

    await t.rpc("test_set_dialog_path", { name: "rundtur.skcas" });
    await t.page.keyboard.press("Control+s");
    await t.until(async () => (await t.page.title()) === "rundtur – SkoleCAS", "lagringen");
    assert.ok(existsSync(join(t.work, "rundtur.skcas")));

    await t.page.getByRole("button", { name: "Arkiv" }).click();
    await t.page.getByRole("menuitem", { name: "Ny", exact: true }).click();
    await t.until(async () => (await t.objects()).length === 0, "et tomt dokument");

    await t.page.keyboard.press("Control+o");
    await t.until(async () => (await t.objects()).length === before.length, "åpningen");
    assert.deepEqual(await summary(), before);
    assert.equal((await t.casRows()).length, rows);
    await t.page.locator(".cas-row").nth(rows - 1).waitFor();

    // Nylig brukte filer kan åpnes fra menyen, med spørsmål når noe ville gått tapt.
    await t.type("q = 7");
    await t.page.getByRole("button", { name: "Arkiv" }).click();
    await t.page.getByRole("menuitem", { name: "Åpne «rundtur»" }).click();
    const ask = t.page.getByRole("dialog", { name: "Lagre endringene?" });
    await ask.getByRole("button", { name: "Ikke lagre" }).click();
    await t.until(async () => (await t.objects()).length === before.length, "gjenåpningen");
  });

  it("lagrer fra spørsmålet når vinduet lukkes", async () => {
    await t.type("a = 3");
    const ask = t.page.getByRole("dialog", { name: "Lagre endringene?" });
    await t.page.evaluate(() => window.dispatchEvent(new CustomEvent("skolecas:close-requested")));
    // Avbrytes filvelgeren, blir spørsmålet stående.
    await ask.getByRole("button", { name: "Lagre …", exact: true }).click();
    await t.idle();
    assert.ok(await ask.isVisible());
    await t.rpc("test_set_dialog_path", { name: "lukket.skcas" });
    await ask.getByRole("button", { name: "Lagre …", exact: true }).click();
    await ask.waitFor({ state: "detached" });
    assert.ok(existsSync(join(t.work, "lukket.skcas")));
    assert.equal((await t.rpc("document_state")).dirty, false);
  });

  it("tilbyr gjenoppretting etter en avbrutt økt", async () => {
    await t.typeWithSliders("f(x) = m x");
    await t.rpc("autosave");
    await t.rpc("test_restart");
    assert.equal((await t.objects()).length, 0);
    await t.reload();
    const ask = t.page.getByRole("dialog", { name: "Gjenopprette arbeid?" });
    await ask.waitFor();
    // Spørsmålet kan ikke lukkes uten svar.
    await t.page.keyboard.press("Escape");
    await t.page.keyboard.press("Escape");
    await t.idle();
    assert.ok(await ask.isVisible());
    await ask.getByRole("button", { name: "Gjenopprett" }).click();
    await t.until(async () => (await t.objects()).length === 2, "gjenopprettingen");
    await t.page.locator(".cas-row").first().waitFor();
    assert.equal((await t.rpc("document_state")).dirty, true);
  });

  describe("startdelapp og navnet Utforsk", () => {
    const apps = () => t.tabs().getByRole("tab");
    const current = async () =>
      (await apps().evaluateAll((all) => all.find((b) => b.ariaSelected === "true")?.textContent)) ?? "";
    const newDocument = async () => {
      const before = (await t.rpc("document_state")).generation;
      await t.page.keyboard.press("Control+n");
      const discard = t.page.getByRole("dialog").getByRole("button", { name: "Ikke lagre" });
      if (await discard.count()) await discard.click();
      await t.until(async () => (await t.rpc("document_state")).generation !== before, "nytt dokument");
    };

    it("starter i CAS, med CAS først i fanene", async () => {
      await t.reset({ start: null });
      assert.deepEqual(await apps().allTextContents(), [
        "CAS",
        "3D",
        "Regneark",
        "Python",
        "Sannsynlighet",
        "Kalkulator",
      ]);
      assert.equal(await current(), "CAS");
      await t.page.getByRole("combobox", { name: "CAS-inntasting for rad 1" }).waitFor();
    });

    // Før: lagret i Graf og åpnet i Graf. Graf er fjernet, så 3D er delappen dokumentet lagres i.
    it("gir CAS ved «Nytt», men åpner et dokument lagret i 3D i 3D", async () => {
      await t.type("a = 1");
      await t.app("3D");
      assert.equal(await current(), "3D");
      await t.rpc("test_set_dialog_path", { name: "rom.skcas" });
      assert.deepEqual(await t.rpc("save", { saveAs: true }), { done: true });
      await newDocument();
      await t.until(async () => (await current()) === "CAS", "CAS etter «Nytt»");
      await t.page.keyboard.press("Control+o");
      await t.until(async () => (await current()) === "3D", "3D, slik dokumentet ble lagret");
      await t.until(() => t.named("a"), "objektet i dokumentet");
    });

    it("heter «Utforsk» på bokmål og nynorsk og «Explore» på engelsk (bare i 3D)", async () => {
      await t.app("3D");
      await t.page.locator(".space[data-quality]").waitFor();
      await t.show("Utforsk");
      const title = () => t.page.locator(".panel-algebra .panelhode h2");
      assert.equal(await title().textContent(), "Utforsk");
      for (const [id, name] of [
        ["nn", "Utforsk"],
        ["en", "Explore"],
      ]) {
        await t.language(id);
        assert.equal(await title().textContent(), name, id);
        assert.ok(!/algebra/i.test(await title().textContent()), id);
      }
    });
  });
});
