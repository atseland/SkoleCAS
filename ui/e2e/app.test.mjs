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
    assert.equal(await t.page.locator("[data-row]").count(), 4);

    const field = t.page.getByRole("combobox", { name: "Inntasting" });
    await field.fill("g(x) = Q(x)");
    await field.press("Enter");
    await t.page.getByRole("alert").getByText("Ukjent funksjon «Q».").waitFor();
  });

  it("lager glidere for frie parametre, og grafen følger dem", async () => {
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

  it("avviser navn som ikke er definert, og lager glidere bare når eleven ber om det", async () => {
    const field = t.page.getByRole("combobox", { name: "Inntasting" });
    await field.fill("f(x) = a x^2 + b");
    await t.idle();
    // Uten feil gjør Skift+Enter det Enter gjør: inntastingen avvises, ingenting lages.
    await field.press("Shift+Enter");
    const alert = t.page.locator("#algebra-error");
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
  it("når knappen i feilen med Skift+Tab, og lager glidere med Enter", { skip: BROWSER === "webkit" }, async () => {
    const field = t.page.getByRole("combobox", { name: "Inntasting" });
    await field.fill("f(x) = a x^2 + b");
    await t.idle();
    await field.press("Enter");
    const alert = t.page.locator("#algebra-error");
    await alert.getByText("a, b er ikke definert.").waitFor();
    await field.press("Shift+Tab");
    const button = alert.getByRole("button", { name: "Lag glidere a, b" });
    assert.equal(await button.evaluate((el) => el === document.activeElement), true);
    await t.page.keyboard.press("Enter");
    await t.until(async () => (await field.inputValue()) === "", "knappen sendte inntastingen");
    assert.equal((await t.objects()).length, 3);
  });

  it("Skift+Enter virker ikke etter at teksten er endret, og gjelder den nye feilen", async () => {
    const field = t.page.getByRole("combobox", { name: "Inntasting" });
    await field.fill("f(x) = a x");
    await t.idle();
    await field.press("Enter");
    const alert = t.page.locator("#algebra-error");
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

  it("lager glidere med knappen også i Geometri", async () => {
    await t.app("Geometri");
    // Algebrapanelet hentes fram fra sidefeltet.
    await t.side("Utforsk");
    const label = await t.typeWithSliders("g(x) = c x + d");
    assert.equal(label, "Lag glidere c, d");
    assert.deepEqual((await t.objects()).map((o) => o.name), ["g", "c", "d"]);
  });

  it("avviser en redefinisjon som trenger glidere, og lar raden stå", async () => {
    await t.type("f(x) = x^2");
    await t.press(t.page.locator("[data-row] .definition"));
    const edit = t.page.getByRole("combobox", { name: "Rediger definisjonen" });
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

  it("lager glidere med Skift+Enter når en rad redigeres", async () => {
    await t.type("f(x) = x^2");
    await t.press(t.page.locator("[data-row] .definition"));
    const edit = t.page.getByRole("combobox", { name: "Rediger definisjonen" });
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

  it("bygger en trekant med verktøyene", async () => {
    await t.app("Geometri");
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
    assert.equal((await t.named("poly1")).decimalValue.text, "3");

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
    await t.app("Geometri");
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

  it("lager punkter fra forslagene, og de følger glideren", async () => {
    await t.typeWithSliders("f(x) = x^2 - k");
    await t.page.getByRole("slider", { name: "Glider k" }).fill("4");
    await t.until(async () => (await t.named("k")).slider.value === 4, "glideren");
    const row = t.page.getByRole("listitem", { name: /Objekt f\(x\)/ });
    /** Forslaget står på linjen, eller under «Mer …» når det ikke er plass. */
    const suggest = async (name) => {
      await t.idle();
      const chip = row.getByRole("button", { name, exact: true });
      if (await chip.isVisible()) return chip.click();
      await row.getByRole("button", { name: "Mer …" }).click();
      await t.page.getByRole("menu", { name: "Forslag" }).getByRole("menuitem", { name, exact: true }).click();
    };
    await row.click({ position: { x: 5, y: 5 } });
    await row.getByRole("button", { name: "Nullpunkter" }).click();
    await t.until(async () => (await t.objects()).length === 4, "nullpunktene");
    assert.equal((await t.named("A")).decimalValue.text, "(-2, 0)");
    assert.equal((await t.named("B")).decimalValue.text, "(2, 0)");
    await row.click({ position: { x: 5, y: 5 } });
    await suggest("Topp- og bunnpunkt");
    // Forslagene tegnes på nytt når innholdet er endret.
    await t.idle();
    await suggest("Skjæring med y-aksen");
    await t.type("g(x) = x + 2");
    await row.click({ position: { x: 5, y: 5 } });
    await suggest("Skjæring mellom to grafer");
    await t.until(async () => (await t.objects()).length === 9, "skjæringspunktene");
    await t.page.getByRole("slider", { name: "Glider k" }).fill("1");
    await t.until(async () => (await t.named("A")).decimalValue.text === "(-1, 0)", "at A følger");
  });

  it("lagrer, lukker og åpner et dokument uten å miste noe", async () => {
    await t.app("Geometri");
    await t.tool("Mangekant");
    for (const [x, y] of [[0, 0], [3, 0], [0, 2], [0, 0]]) await t.click(x, y);
    await t.until(async () => (await t.objects()).length === 7, "trekanten");
    await t.app("Graf");
    await t.type("f(x) = a x^2 + y(C)");
    await t.type("L = {(1, 1), (2, a)}");
    const before = await summary();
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
    await t.page.locator("[data-row]").nth(before.length - 1).waitFor();

    // Nylig brukte filer kan åpnes fra menyen, med spørsmål når noe ville gått tapt.
    await t.type("q = 7");
    await t.page.getByRole("button", { name: "Arkiv" }).click();
    await t.page.getByRole("menuitem", { name: "Åpne «rundtur»" }).click();
    const ask = t.page.getByRole("dialog", { name: "Ulagrede endringer" });
    await ask.getByRole("button", { name: "Ikke lagre" }).click();
    await t.until(async () => (await t.objects()).length === before.length, "gjenåpningen");
  });

  it("lagrer fra spørsmålet når vinduet lukkes", async () => {
    await t.type("a = 3");
    const ask = t.page.getByRole("dialog", { name: "Ulagrede endringer" });
    await t.page.evaluate(() => window.dispatchEvent(new CustomEvent("skolecas:close-requested")));
    // Avbrytes filvelgeren, blir spørsmålet stående.
    await ask.getByRole("button", { name: "Lagre", exact: true }).click();
    await t.idle();
    assert.ok(await ask.isVisible());
    await t.rpc("test_set_dialog_path", { name: "lukket.skcas" });
    await ask.getByRole("button", { name: "Lagre", exact: true }).click();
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
    await t.page.locator("[data-row]").nth(1).waitFor();
    assert.equal((await t.rpc("document_state")).dirty, true);
  });

  describe("startdelapp og navnet Utforsk", () => {
    const apps = () => t.page.getByRole("navigation", { name: "Velg app" }).getByRole("button");
    const current = async () =>
      (await apps().evaluateAll((all) => all.find((b) => b.ariaCurrent === "true")?.textContent)) ?? "";
    const sideButtons = () => t.page.locator("nav.sidebar button:not(.keyboard-toggle)");
    const newDocument = async () => {
      const before = (await t.rpc("document_state")).generation;
      await t.page.keyboard.press("Control+n");
      const discard = t.page.getByRole("dialog").getByRole("button", { name: "Ikke lagre" });
      if (await discard.count()) await discard.click();
      await t.until(async () => (await t.rpc("document_state")).generation !== before, "nytt dokument");
    };

    it("starter i CAS, med CAS først i delapp-raden og i sidefeltet", async () => {
      await t.reset({ start: null });
      assert.deepEqual(await apps().allTextContents(), [
        "CAS",
        "Graf",
        "Geometri",
        "3D",
        "Regneark",
        "Python",
        "Sannsynlighet",
        "Kalkulator",
      ]);
      assert.equal(await current(), "CAS");
      const side = await sideButtons().allTextContents();
      assert.deepEqual(side.slice(0, 2), ["CAS", "Utforsk"]);
      await t.page.getByRole("combobox", { name: "CAS-inntasting for rad 1" }).waitFor();
    });

    it("gir CAS ved «Nytt», men åpner et dokument lagret i Graf i Graf", async () => {
      await t.type("a = 1");
      assert.equal(await current(), "Graf");
      await t.rpc("test_set_dialog_path", { name: "graf.skcas" });
      assert.deepEqual(await t.rpc("save", { saveAs: true }), { done: true });
      await newDocument();
      await t.until(async () => (await current()) === "CAS", "CAS etter «Nytt»");
      // «Nytt» gjelder også fra de andre delappene.
      await t.app("Geometri");
      await newDocument();
      await t.until(async () => (await current()) === "CAS", "CAS etter «Nytt» fra Geometri");
      await t.page.keyboard.press("Control+o");
      await t.until(async () => (await current()) === "Graf", "Graf, slik dokumentet ble lagret");
      await t.until(() => t.named("a"), "objektet i dokumentet");
    });

    it("heter «Utforsk» på bokmål og nynorsk og «Explore» på engelsk", async () => {
      await t.side("CAS");
      assert.ok((await sideButtons().allTextContents()).includes("Utforsk"));
      for (const [id, name] of [
        ["nn", "Utforsk"],
        ["en", "Explore"],
      ]) {
        await t.page.locator(".topbar select").selectOption(id);
        await t.idle();
        const side = await sideButtons().allTextContents();
        assert.equal(side[1], name, id);
        assert.ok(!side.some((s) => /algebra/i.test(s)), id);
      }
    });
  });
});
