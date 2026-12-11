// Dokumentbundet tilstand, angring og flyt (fiksbølge R3c): det som hører til et dokument følger
// ikke med til det neste, ingenting forsvinner uten å si fra, og sene svar skriver ikke over nyere
// inntasting.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { coordinates, start } from "./harness.mjs";

let t;

describe("Dokumenttilstand, angring og flyt", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.page.unrouteAll({ behavior: "wait" });
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
    const alerts = await t.page.locator(".toasts [role=alert]").allTextContents();
    assert.deepEqual(alerts, [], "uventet feilmelding");
  });

  const input = () => t.field();
  const casField = (row) => t.page.getByRole("combobox", { name: `CAS-inntasting for rad ${row}` });
  const calcField = () => t.page.getByRole("combobox", { name: "Regnestykke" });
  const toastUndo = () => t.page.locator(".toasts").getByRole("button", { name: "Angre" });
  const cell = (name) => t.page.locator(`[data-cell="${name}"]`);
  const address = () => t.page.getByRole("textbox", { name: "Celle eller område" });
  const sheetCopy = (range, inputs = false) => t.rpc("sheet_copy", { range, inputs });

  const key = async (name) => {
    await t.idle();
    await t.page.keyboard.press(name);
    await t.idle();
  };
  /** Skriv i feltet og trykk en tast, etter at forslagene har bestemt seg. */
  const enter = async (field, text, name = "Enter") => {
    await t.idle();
    await field.fill(text);
    await t.idle();
    await field.press(name);
    await t.idle();
  };
  /** Nytt dokument fra tastaturet, uten å lagre det forrige. */
  const newDocument = async () => {
    const before = (await t.rpc("document_state")).generation;
    await key("Control+n");
    const discard = t.page.getByRole("dialog").getByRole("button", { name: "Ikke lagre" });
    if (await discard.count()) await discard.click();
    await t.until(
      async () => (await t.rpc("document_state")).generation !== before,
      "det nye dokumentet",
    );
  };
  const openSheet = async () => {
    await t.show("Regneark");
    await cell("A1").waitFor();
    await t.idle();
  };
  const goTo = async (range) => {
    await t.idle();
    await address().fill(range);
    await address().press("Enter");
    await t.idle();
  };
  /** Utklippstavlen etterlignes i siden, så skrivebordets utklippstavle ikke røres. */
  const clipboard = async (type, text = null) => {
    await t.idle();
    const result = await t.page.evaluate(
      ([type, text]) => {
        const data = new DataTransfer();
        if (text !== null) data.setData("text/plain", text);
        document
          .querySelector(".sheet-editor")
          .dispatchEvent(
            new ClipboardEvent(type, { clipboardData: data, bubbles: true, cancelable: true }),
          );
        return data.getData("text/plain");
      },
      [type, text],
    );
    await t.idle();
    return result;
  };

  /**
   * Hold igjen kallene `wanted` velger, til `release` kalles. `arrived` venter på det første, og
   * `seen` er kallene som er sett. Mens et kall holdes, blir grensesnittet ikke ledig.
   */
  async function hold(wanted) {
    let release;
    let found;
    const gate = new Promise((done) => (release = done));
    const first = new Promise((done) => (found = done));
    const seen = [];
    const arrived = () =>
      Promise.race([
        first,
        new Promise((_, failed) =>
          setTimeout(() => failed(new Error("kallet kom aldri")), 30_000).unref(),
        ),
      ]);
    await t.page.route("**/rpc", async (route) => {
      const call = JSON.parse(route.request().postData());
      if (wanted(call)) {
        seen.push(call);
        found();
        await gate;
      }
      await route.continue();
    });
    return { release, seen, arrived };
  }
  const closeAlerts = async () => {
    const close = t.page.locator(".toasts [role=alert]").getByRole("button", { name: "Lukk" });
    while (await close.count()) await t.press(close.first());
  };
  /** Svar med en motorfeil på `command`. */
  const failing = (command, message) =>
    t.page.route("**/rpc", async (route) => {
      if (JSON.parse(route.request().postData()).command !== command) return route.continue();
      await route.fulfill({
        contentType: "application/json",
        body: JSON.stringify({ error: message }),
      });
    });

  // Utklippet i regnearket.

  it("limer inn det som ble kopiert, også etter endringer og i et nytt dokument", async () => {
    await t.rpc("sheet_paste", { cell: "A1", text: "1\t=A1*2" });
    await t.reload();
    await openSheet();
    await cell("B1").click();
    const taken = await t.until(async () => (await clipboard("copy")) || false, "kopien");
    assert.equal(taken, "2");
    await cell("B1").click();
    await t.page.keyboard.type("999");
    await key("Enter");
    await cell("B3").click();
    await clipboard("paste", taken);
    await t.until(async () => (await sheetCopy("B3", true)) === "=A3*2", "formelen slik den var");

    await newDocument();
    await openSheet();
    await cell("B5").click();
    await clipboard("paste", taken);
    await t.until(
      async () => (await sheetCopy("B5", true)) === "=A5*2",
      "utklippet i nytt dokument",
    );
    assert.equal(await sheetCopy("B1", true), "");
  });

  // Utkast og dokumentbytte.

  it("tar ikke med utkast fra CAS og algebrafeltet til et nytt dokument", async () => {
    await t.app("2D");
    await casField(1).fill("123 + 4");
    await newDocument();
    assert.equal(await casField(1).inputValue(), "");
    await t.show("CAS");
    await input().fill("f(x) = ");
    await newDocument();
    assert.equal(await input().inputValue(), "");
  });

  it("lar ikke utelatte funksjoner treffe objekter i neste dokument", async () => {
    await t.type("f(x) = x");
    await t.show("Verditabell");
    const box = () => t.page.getByRole("group", { name: "Funksjoner" }).getByRole("checkbox");
    await box().uncheck();
    await newDocument();
    await t.show("CAS");
    await t.type("g(x) = x");
    await t.show("Verditabell");
    assert.equal(await box().isChecked(), true);
  });

  it("lar ikke merking treffe objekter i neste dokument", async () => {
    await t.type("f(x) = x");
    await t.casLine(1).click({ modifiers: ["ControlOrMeta"], position: { x: 40, y: 8 } });
    await t.page.locator(".cas-row.marked").waitFor();
    await newDocument();
    await t.show("CAS");
    await t.type("g(x) = x");
    assert.equal(await t.page.locator(".cas-row.marked").count(), 0);
  });

  it("spør om lagring når en celle er halvskrevet, og tar den ikke med videre", async () => {
    await openSheet();
    await cell("A1").click();
    await t.page.keyboard.type("123");
    await t.idle();
    await t.page.keyboard.press("Control+n");
    const dialog = t.page.getByRole("dialog");
    await dialog.getByRole("button", { name: "Ikke lagre" }).click();
    await t.until(async () => !(await t.rpc("document_state")).dirty, "det nye dokumentet");
    await openSheet();
    assert.equal(await sheetCopy("A1"), "");
    assert.equal(await cell("A1").textContent(), "");
    assert.equal(await t.page.locator(".sheet-editor.editing").count(), 0);
  });

  // Tegning etter temabytte, og angring i tekstfelt.

  it("tegner lerretet med de nye fargene straks temaet byttes", async () => {
    await t.idle();
    await t.chooseTheme("Lyst");
    // Motorkallene holdes igjen, så ingen senere henting tegner lerretet på nytt.
    const held = await hold(() => true);
    // Visning står åpen fra forrige valg; klikket går uten å vente på motoren.
    await t.page
      .getByRole("dialog", { name: "Visning" })
      .getByRole("button", { name: "Mørkt", exact: true })
      .click();
    await t.page.waitForFunction(() => document.documentElement.dataset.theme === "dark");
    await t.page.evaluate(
      () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
    );
    const found = await t.page.evaluate(() => {
      const probe = document.createElement("span");
      probe.style.color = "var(--axis)";
      document.body.append(probe);
      const wanted = getComputedStyle(probe).color.match(/\d+/g).slice(0, 3).map(Number);
      probe.remove();
      const canvas = document.querySelector(".graphics canvas");
      const { data } = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height);
      let count = 0;
      for (let i = 0; i < data.length; i += 4) {
        // Aksene tegnes litt gjennomsiktig; fargen leses uten forhåndsmultiplisering.
        if (data[i + 3] >= 128 && wanted.every((v, k) => Math.abs(data[i + k] - v) <= 2)) count++;
      }
      return count;
    });
    held.release();
    assert.ok(found > 100, `${found} piksler i den nye aksefargen`);
  });

  it("lar tekstområder angre selv", async () => {
    await t.type("a = 1");
    await t.app("Sannsynlighet");
    await t.page.getByRole("button", { name: "Hypotesetest", exact: true }).click();
    const area = t.page.getByRole("textbox", { name: /^Eller data/ });
    await area.click();
    await t.page.keyboard.type("1 2 3");
    await key("Control+z");
    assert.ok(await t.named("a"), "objektet står");
  });

  // Escape, angring og beskjeder.

  it("sletter ikke en ny CAS-rad med Escape, og kan angre forkastet redigering", async () => {
    await t.app("2D");
    await casField(1).fill("x^2 - 2x - 3 = 0");
    await key("Escape");
    await key("Escape");
    assert.equal(await casField(1).inputValue(), "x^2 - 2x - 3 = 0");
    await enter(casField(1), "1 + 1");
    await casField(1).fill("1 + 2");
    await t.idle();
    await casField(1).press("Escape");
    await t.idle();
    if ((await casField(1).inputValue()) !== "1 + 1") await key("Escape");
    assert.equal(await casField(1).inputValue(), "1 + 1");
    await t.press(toastUndo());
    assert.equal(await casField(1).inputValue(), "1 + 2");
    assert.equal((await t.rpc("cas_rows")).length, 1, "angringen rørte ikke dokumentet");
  });

  it("kan angre at kalkulatorhistorikken tømmes", async () => {
    const sent = [];
    const record = (request) => {
      const command = request.url().endsWith("/rpc") && request.postDataJSON().command;
      if (command && command.startsWith("calc")) sent.push(command);
    };
    t.page.on("request", record);
    await t.app("Kalkulator");
    await enter(calcField(), "1 + 1");
    const entries = t.page.locator(".calc-row");
    await t.until(async () => (await entries.count()) === 1, "svaret");
    // Historikken hentes én gang, og hver utregning er ett kall.
    await t.show("CAS");
    await t.app("Kalkulator");
    await t.idle();
    assert.deepEqual(sent, ["calc_history", "calc_run"]);
    t.page.off("request", record);
    // Motoren husker den, så den står der også når vinduet lastes på nytt.
    await t.page.reload();
    await t.idle();
    await t.app("Kalkulator");
    await t.until(async () => (await entries.count()) === 1, "historikken etter omlasting");
    await t.press(t.page.getByRole("button", { name: "Tøm historikken" }));
    assert.equal(await entries.count(), 0);
    await t.press(toastUndo());
    assert.equal(await entries.count(), 1);
  });

  // Som i Utforsk går s med A, og raden til s går også (C5); meldingen sier det (flow.deletedOne).
  it("sier hva som ble slettet sammen med et punkt, og kan angre", async () => {
    await t.type("A = (0, 0)");
    await t.type("B = (2, 0)");
    await t.type("s = Linjestykke(A, B)");
    const remove = async (name) => {
      const row = (await t.casRows()).findIndex((r) => r.defines === name) + 1;
      await t.press(t.casLine(row).getByRole("button", { name: `Slett rad ${row}`, exact: true }));
    };
    await remove("A");
    await t.page
      .locator(".toasts")
      .getByText("Slettet A og 1 objekt som bygde på det: s")
      .waitFor();
    assert.deepEqual(
      (await t.casRows()).map((r) => r.defines),
      ["B"],
    );
    await t.press(toastUndo());
    await t.until(async () => (await t.objects()).length === 3, "angringen");
    // Etter en annen endring ville «Angre» tatt feil steg, så knappen forsvinner.
    await remove("A");
    await toastUndo().waitFor();
    await t.type("c = 3");
    await t.until(async () => (await toastUndo().count()) === 0, "at knappen forsvinner");
  });

  // Statistikk fra regnearket.

  it("åpner statistikken med regresjon når to tallkolonner er merket", async () => {
    await t.rpc("sheet_paste", { cell: "A1", text: "1\t3\n2\t5\n3\t7" });
    await t.reload();
    await openSheet();
    const tools = t.page.getByRole("toolbar", { name: "Regnearkverktøy" });
    const statistics = () =>
      t.press(tools.getByRole("button", { name: "Statistikk og regresjon" }));
    // Én knapp; uten to kolonner sier dialogen hva regresjon trenger.
    assert.equal(await tools.getByRole("button", { name: /Regresjon|Statistikk/ }).count(), 1);
    await goTo("A1:A3");
    await statistics();
    const dialog = t.page.getByRole("dialog");
    const regression = dialog.getByRole("button", { name: "Regresjon", exact: true });
    assert.equal(await regression.isDisabled(), true);
    await dialog.getByText("Regresjon trenger to kolonner.").waitFor();
    await t.press(dialog.getByRole("button", { name: "Lukk" }).last());
    await t.closed(dialog);
    await goTo("A1:B3");
    await statistics();
    const pressed = (name) =>
      dialog.getByRole("button", { name, exact: true }).getAttribute("aria-pressed");
    assert.equal(await pressed("Regresjon"), "true");
    await t.press(dialog.getByRole("button", { name: "Én variabel" }));
    const data = dialog.getByRole("combobox", { name: "Data" });
    assert.equal(await data.inputValue(), "B1:B3");
    await data.selectOption("A1:B3");
    await dialog.getByText("slår sammen kolonnene").waitFor();
  });

  // Feil ved feltet.

  it("viser inntastingsfeil ved feltet i CAS og kalkulatoren", async () => {
    const atField = async (field) => {
      await t.until(async () => (await field.getAttribute("aria-invalid")) === "true", "feilen");
      const id = await field.getAttribute("aria-describedby");
      assert.ok(id, "feltet peker på feilen");
      const error = t.page.locator(`#${id}`);
      assert.equal(await error.getAttribute("role"), "alert");
      const [above, below] = [await error.boundingBox(), await field.boundingBox()];
      const gap = Math.min(
        Math.abs(below.y - (above.y + above.height)),
        Math.abs(above.y - (below.y + below.height)),
      );
      // Navnet på raden står mellom feilen og feltet.
      assert.ok(gap < 48, `${gap} px mellom felt og feil`);
      await field.fill("1");
      await t.until(async () => (await error.count()) === 0, "at feilen fjernes");
    };
    await t.app("2D");
    await enter(casField(1), "2 +");
    await atField(casField(1));
    await t.app("Kalkulator");
    await enter(calcField(), "2 +");
    await atField(calcField());
  });

  // CAS-definisjoner.

  // Merknaden i Utforsk om definisjoner som bare står i CAS (`.cas-only`) er borte med Utforsk;
  // øyet på raden er veien til å vise og skjule dem.
  it("skjuler og viser en CAS-definisjon med øyet på raden", async () => {
    await t.app("2D");
    await enter(casField(1), "p(x) := x^2");
    await t.page
      .locator(".cas-row")
      .first()
      .locator(".cas-tag", { hasText: "Definisjon" })
      .waitFor();
    // En funksjon fra CAS tegnes med en gang.
    const eye = t.page
      .locator(".cas-row")
      .first()
      .getByRole("button", { name: /Vis i grafikk/ });
    await t.until(async () => (await eye.getAttribute("aria-pressed")) === "true", "at p vises");
    await eye.click();
    await t.until(
      async () => (await eye.getAttribute("aria-pressed")) === "false",
      "at p er skjult",
    );
    await eye.click();
    await t.until(() => t.named("p"), "objektet");
  });

  // Funksjoner uten verdier og erstattede definisjoner.

  it("sier fra om en funksjon uten verdier", async () => {
    await t.type("h(x) = 1/0");
    await t.casLine(1).getByText("ingen graf").waitFor();
  });

  // Ett navn har én definisjon (R-a, brukerens valg 2026-12-09, Q10): en ny definisjon av f
  // avvises og peker til raden som definerer f. Objektet er uendret.
  it("avviser en andre definisjon av samme navn og peker til den første", async () => {
    await t.type("f(x) := x");
    const row = await t.casType("f(x) := x^2", { rejected: true });
    await t.casLine(row).getByText("f er alt definert i rad 1.").waitFor();
    await t.casLine(row).getByRole("button", { name: "Gå til rad 1" }).click();
    assert.equal((await t.named("f")).text, "f(x) = x");
    assert.equal(await toastUndo().count(), 0);
    assert.equal(await t.casEye(1).count(), 1, "den første raden viser f");
  });

  it("sier fra om en funksjon som er for tung å regne ut", async () => {
    // Hvert ledd kaller det forrige, så a_70 går dypere enn taket for dybde.
    await t.rpc("eval_input", { text: "a_1(x) = x + 1" });
    for (let i = 2; i < 70; i++) {
      await t.rpc("eval_input", { text: `a_${i}(x) = a_${i - 1}(x) + 1` });
    }
    await t.type("a_70(x) = a_69(x) + 1");
    await (await t.casRowFor("a_70(x) = a_69(x) + 1"))
      .getByText("For tung å regne ut, dobbeltsjekk oppgaven.")
      .waitFor();
  });

  it("lagrer med Ctrl+S fra Egenskaper-dialogen, med teksten som står i feltet", async () => {
    await t.type("A = (1, 2)");
    const box = await t.casProperties("A = (1, 2)");
    await box.getByRole("textbox", { name: "Bildetekst" }).fill("skrevet, ikke forlatt");
    await t.rpc("test_set_dialog_path", { name: "egenskaper.skcas" });
    await t.page.keyboard.press("Control+s");
    await t.until(async () => (await t.page.title()) === "egenskaper – SkoleCAS", "lagringen");
    const [a] = await t.rpc("object_props", { ids: [(await t.named("A")).id] });
    assert.equal(a.caption, "skrevet, ikke forlatt");
    await box.getByRole("button", { name: "Ferdig", exact: true }).click();
  });

  // Ugyldige parametre i sannsynlighet.

  it("beholder graf og grenser ved en ugyldig parameter, med feilen ved feltet", async () => {
    await t.app("Sannsynlighet");
    const panel = t.page.getByRole("region", { name: "Sannsynlighet", exact: true });
    const field = (name) => panel.getByRole("textbox", { name, exact: true });
    await panel.locator(".probability-value output").waitFor();
    const bound = await field("Øvre grense b").inputValue();
    await enter(field("p"), "2");
    const row = panel
      .locator(".probability-parameter")
      .filter({ has: t.page.locator("#probability-p") });
    await row.getByRole("alert").getByText("p må være").waitFor();
    assert.equal(await field("Øvre grense b").inputValue(), bound);
    assert.equal(await panel.locator(".probability-display.stale").count(), 1);
    await enter(field("p"), "0.4");
    await t.until(
      async () => (await panel.locator(".stale").count()) === 0,
      "at grafen gjelder igjen",
    );
  });

  // Skriving og piltaster mens svaret ventes.

  // I CAS flyttes det som ble skrevet imens, til feltet nederst, som da er neste rad.
  /** @type {[string, string, () => import("playwright-core").Locator][]} */
  const apps = [
    ["2D", "cas_eval", input],
    ["Kalkulator", "calc_run", calcField],
  ];
  for (const [app, command, field] of apps) {
    it(`beholder det som skrives mens svaret ventes (${app})`, async () => {
      await t.app(app);
      await field().fill("1 + 1");
      await t.idle();
      const held = await hold((call) => call.command === command);
      await field().press("Enter");
      await held.arrived();
      await field().fill("2 + 3");
      held.release();
      await t.idle();
      assert.equal(held.seen.length, 1);
      assert.equal(await field().inputValue(), "2 + 3");
    });
  }

  it("sender en redigert rad bare én gang når fokus flyttes før svaret", async () => {
    await t.type("a = 1");
    // I CAS redigeres raden i sitt eget felt.
    const edit = t.casField(1);
    await edit.fill("a = 2");
    await t.idle();
    const held = await hold((call) => call.command === "cas_eval");
    await edit.press("Enter");
    await held.arrived();
    await input().focus();
    held.release();
    await t.idle();
    assert.equal(held.seen.length, 1);
  });

  it("flytter et punkt like mange hakk som piltasten trykkes, også når tegningen henger", async () => {
    await t.type("A = (1, 1)");
    const canvas = t.canvas();
    await canvas.focus();
    await key("n");
    const held = await hold((call) => call.command === "draw_list");
    await t.page.keyboard.press("Shift+ArrowRight");
    await held.arrived();
    await t.page.keyboard.press("Shift+ArrowRight");
    await t.page.keyboard.press("Shift+ArrowRight");
    held.release();
    await t.idle();
    // Ett hakk er 10 piksler (NUDGE_PX i canvasKeys.ts), tre trykk gir tre hakk.
    const view = (await t.rpc("view_state")).graphics;
    const perPixel = (view.xmax - view.xmin) / (await canvas.boundingBox()).width;
    const [x] = coordinates(await t.named("A"));
    assert.ok(
      Math.abs(x - (1 + 3 * 10 * perPixel)) < 0.02,
      `x = ${x}, ventet ${1 + 30 * perPixel}`,
    );
  });

  it("beholder parametre som endres mens grensen løses", async () => {
    await t.app("Sannsynlighet");
    const panel = t.page.getByRole("region", { name: "Sannsynlighet", exact: true });
    const field = (name) => panel.getByRole("textbox", { name, exact: true });
    await panel.locator(".probability-value output").waitFor();
    await t.idle();
    const held = await hold((call) => call.command === "probability_compute" && call.args.target);
    await field("Sannsynlighet").fill("0.5");
    await field("Sannsynlighet").press("Enter");
    await held.arrived();
    await field("n").fill("40");
    await field("n").press("Enter");
    held.release();
    await t.idle();
    const stored = await t.rpc("probability_settings");
    assert.equal(stored.params.binomial?.n, "40");
    const solved = await t.rpc("probability_compute", { settings: stored, target: "0.5" });
    assert.equal(stored.b, solved.result.b.text, "grensen er løst for den nye n");
  });

  // Feil fra motoren vises.

  it("viser feil fra motoren i stedet for å svelge dem eller skylde på utklippstavlen", async () => {
    await t.type("f(x) = x");
    await failing("suggestions", "forslagene sviktet");
    // CAS spør om forslag når «Flere» åpnes for en funksjonsrad.
    await t.casMenu(1);
    await t.page.getByRole("alert").getByText("forslagene sviktet").waitFor();
    await t.page.keyboard.press("Escape");
    await t.page.unrouteAll({ behavior: "wait" });
    await openSheet();
    await cell("A1").click();
    await failing("sheet_paste_clip", "innlimingen sviktet");
    await clipboard("paste", "1");
    await t.page.getByRole("alert").getByText("innlimingen sviktet").waitFor();
    // Den første feilen står fortsatt.
    await t.page.getByRole("alert").getByText("forslagene sviktet").waitFor();
    await closeAlerts();
  });

  it("lar flere feil stå under hverandre til de lukkes", async () => {
    const field = t.field();
    const alerts = t.page.locator(".toasts [role=alert]");
    for (const reason of ["den første", "den andre"]) {
      await failing("cas_eval", reason);
      await field.fill("a = 1");
      await field.press("Enter");
      await alerts.filter({ hasText: reason }).waitFor();
      await t.page.unrouteAll({ behavior: "wait" });
    }
    assert.equal(await alerts.count(), 2);
    await t.press(alerts.filter({ hasText: "den første" }).getByRole("button", { name: "Lukk" }));
    await alerts.filter({ hasText: "den første" }).waitFor({ state: "detached" });
    assert.equal(await alerts.count(), 1);
    await closeAlerts();
  });
});
