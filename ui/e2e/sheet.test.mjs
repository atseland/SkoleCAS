import assert from "node:assert/strict";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("Regneark, statistikk og verditabell i nettleseren", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const panel = (name) => t.show(name);
  const cell = (name) => t.page.locator(`[data-cell="${name}"]`);
  const editor = () => t.page.locator(".sheet-editor");
  const formula = () => t.page.getByRole("combobox", { name: "Formellinje" });
  const address = () => t.page.getByRole("textbox", { name: "Celle eller område" });
  /** En tast sendes først når det er avgjort om forslagslisten er framme og tar den. */
  const key = async (name) => {
    await t.idle();
    await t.page.keyboard.press(name);
  };
  const copy = (range, inputs = false) => t.rpc("sheet_copy", { range, inputs });
  const expect = (range, wanted) =>
    t.until(async () => (await copy(range)) === wanted, `${range} = ${JSON.stringify(wanted)}`);
  const shows = (name, text) =>
    t.until(async () => (await cell(name).textContent()) === text, `at ${name} viser «${text}»`);
  const open = async () => {
    await t.idle();
    // Dokumentet kan alt ha regnearket framme etter en omlasting; da gjør fanen ingenting.
    await panel("Regneark");
    await cell("A1").waitFor();
    await t.idle();
  };
  const goTo = async (range) => {
    await t.idle();
    await address().fill(range);
    await address().press("Enter");
    await t.idle();
  };
  const paste = async (at, text) => {
    await t.rpc("sheet_paste", { cell: at, text });
    // Grensesnittet henter innholdet på nytt etter sine egne endringer; en lasting gjør det samme.
    await t.reload();
    await open();
  };
  const menu = async (name, item) => {
    // En oppdatering som kommer etterpå, lukker menyen.
    await t.idle();
    await cell(name).click({ button: "right" });
    await t.page.getByRole("menuitem", { name: item, exact: true }).click();
    await t.idle();
  };
  const points = async (id) =>
    (await t.drawList()).filter((i) => i.type === "point" && i.object === id).map((i) => i.pos);

  // Solid 2-grunnlaget (fase1-funn R4): dobbeltklikk redigerer cellen som ble klikket, også med Skift
  // holdt nede (da står den forrige aktive cellen igjen etter pekertrykket).
  it("Skift+dobbeltklikk redigerer cellen som ble klikket", async () => {
    await open();
    await cell("A1").click();
    await t.page.keyboard.type("5");
    await key("Enter");
    await expect("A1", "5");
    await cell("A1").click();
    await t.idle();
    await cell("C3").dblclick({ modifiers: ["Shift"] });
    await editor().waitFor();
    await t.page.keyboard.type("7");
    await key("Enter");
    await expect("C3", "7");
    assert.equal(await copy("A1"), "5", "A1 er urørt");
  });

  it("skriver, regner ut og fyller formler med relative referanser", async () => {
    await open();
    await cell("A1").click();
    for (const value of ["1", "2", "3"]) {
      await t.page.keyboard.type(value);
      await key("Enter");
    }
    await expect("A1:A3", "1\n2\n3");
    await goTo("B1");
    await t.page.keyboard.type("=A1*10");
    await key("Enter");
    await shows("B1", "10");

    // Fyllhåndtaket dras to rader nedover.
    await cell("B1").click();
    const handle = await t.page.locator(".sheet-fill").boundingBox();
    const target = await cell("B3").boundingBox();
    await t.page.mouse.move(handle.x + handle.width / 2, handle.y + handle.height / 2);
    await t.page.mouse.down();
    await t.page.mouse.move(target.x + target.width / 2, target.y + target.height / 2, {
      steps: 4,
    });
    await t.page.mouse.up();
    await expect("B1:B3", "10\n20\n30");
    assert.equal(await copy("B3", true), "=A3*10");
    await shows("B3", "30");

    // Formellinjen viser råteksten, F2 redigerer, og Escape forkaster.
    await cell("B2").click();
    await t.until(async () => (await formula().inputValue()) === "=A2*10", "formellinjen");
    await key("F2");
    await t.page.keyboard.type("+1");
    await key("Escape");
    await key("F2");
    await t.page.keyboard.type("+5");
    await key("Enter");
    await shows("B2", "25");

    // Angre virker fra rutenettet.
    await key("Control+z");
    await shows("B2", "20");

    // Merking med tastaturet, Delete tømmer.
    await goTo("A1");
    await key("Shift+ArrowDown");
    await key("Shift+ArrowRight");
    assert.equal(await address().inputValue(), "A1:B2");
    await key("Delete");
    await expect("A1:B3", "\t\n\t\n3\t30");
  });

  it("setter inn referanser ved klikk, og Tab går mot høyre", async () => {
    await open();
    await cell("A1").click();
    await t.page.keyboard.type("4");
    await key("Tab");
    await t.page.keyboard.type("5");
    await key("Tab");
    await t.page.keyboard.type("=");
    await cell("A1").click();
    await t.page.keyboard.type("+");
    await cell("B1").click();
    await key("Enter");
    await shows("C1", "9");
    assert.equal(await copy("C1", true), "=A1+B1");
  });

  it("lar celler følge glidere, og objekter følge celler", async () => {
    await t.type("a = 2");
    await open();
    await cell("A1").click();
    await t.page.keyboard.type("=a*10");
    await key("Enter");
    await shows("A1", "20");

    await panel("Utforsk");
    await t.page.getByRole("slider", { name: "Glider a" }).fill("3");
    await t.type("b = A1 + 1");
    assert.equal((await t.named("b")).decimalValue.text, "31");
    await open();
    await shows("A1", "30");

    // Cellen endres, og objektet følger. En sirkel gjennom begge avvises.
    await cell("A1").click();
    await t.page.keyboard.type("=b");
    await key("Enter");
    await t.page.getByRole("alert").getByText("sirkel").waitFor();
    await shows("A1", "30");
    await cell("A1").click();
    await t.page.keyboard.type("7");
    await key("Enter");
    await t.until(async () => (await t.named("b")).decimalValue.text === "8", "b = 8");
    assert.equal((await t.rpc("document_state")).dirty, true);
  });

  it("lager punkter av to kolonner og tegner dem", async () => {
    await open();
    await paste("A1", "1\t2\n2\t3\n3\t5");
    await goTo("A1:B3");
    await menu("B2", "Lag liste med punkter");
    const list = await t.until(async () => (await t.named("liste1")) ?? false, "listen");
    assert.deepEqual(await points(list.id), [
      [1, 2],
      [2, 3],
      [3, 5],
    ]);
    // Punktene følger cellene.
    await cell("B3").click();
    await t.page.keyboard.type("-1");
    await key("Enter");
    await t.until(async () => (await points(list.id))[2][1] === -1, "det flyttede punktet");

    await goTo("A1:A3");
    await menu("A2", "Lag liste");
    await t.until(
      async () => (await t.named("liste2"))?.decimalValue?.text === "{1, 2, 3}",
      "tallisten",
    );
  });

  it("finner R² = 1 for eksakte data og kopierer modellen til grafikken", async () => {
    await open();
    await paste("A1", "0\t1\n1\t3\n2\t5\n3\t7");
    await goTo("A1:B4");
    await menu("A1", "Statistikk og regresjon");
    const dialog = t.page.getByRole("dialog");
    await dialog.getByText("R² = 1", { exact: true }).waitFor();
    assert.equal(
      await dialog.locator("[data-formula]").getAttribute("data-formula"),
      "y = 2*x + 1",
    );
    // Én variabel fra en regresjon viser y-kolonnen for seg.
    await dialog.getByRole("button", { name: "Én variabel" }).click();
    await t.until(
      async () =>
        (await dialog
          .locator('[data-stat="mean"] dd')
          .textContent()
          .catch(() => "")) === "4",
      "gjennomsnittet av y",
    );
    await dialog.getByRole("button", { name: "Regresjon", exact: true }).click();
    await dialog.getByRole("combobox", { name: "Modell" }).selectOption("logarithmic");
    await dialog.getByRole("alert").getByText("positive").waitFor();
    await dialog.getByRole("combobox", { name: "Modell" }).selectOption("linear");
    await dialog.getByRole("button", { name: "Kopier til grafikk" }).click();
    await dialog.waitFor({ state: "detached" });
    await t.idle();
    const objects = await t.objects();
    assert.deepEqual(
      objects.map((o) => o.kind),
      ["list", "function"],
    );
    assert.equal((await points(objects[0].id)).length, 4);
    assert.ok(
      (await t.drawList()).some((i) => i.type === "polyline" && i.object === objects[1].id),
    );
    // Angreknappen ved grafikken; kvitteringen har sin egen.
    await t.page.locator("header").getByRole("button", { name: "Angre" }).click();
    await t.until(async () => (await t.objects()).length === 0, "ett angresteg");
  });

  it("viser statistikk for én variabel", async () => {
    await open();
    await paste("A1", "2\n4\n4\n4\n5\n5\n7\n9");
    // Kolonneoverskriften merker den brukte delen av kolonnen.
    await t.page.getByRole("columnheader", { name: "A", exact: true }).click();
    await t.page
      .getByRole("toolbar", { name: "Regnearkverktøy" })
      .getByRole("button", { name: "Statistikk" })
      .click();
    const dialog = t.page.getByRole("dialog");
    const value = (name) => dialog.locator(`[data-stat="${name}"] dd`).textContent();
    await dialog.locator('[data-stat="mean"]').waitFor();
    assert.deepEqual(
      await Promise.all(["n", "mean", "median", "stdPopulation", "q1", "q3"].map(value)),
      ["8", "5", "4.5", "2", "4", "6"],
    );
    await dialog.getByRole("img", { name: "Histogram" }).waitFor();
    await dialog.getByRole("button", { name: "Lukk" }).last().click();
  });

  it("kopierer og limer inn, setter inn rader og endrer kolonnebredden", async () => {
    await open();
    await paste("A1", "1\t=A1*2\n5");
    // Utklippstavlen etterlignes i siden, så skrivebordets utklippstavle ikke røres.
    const clipboard = async (type, text) => {
      // Det merkede hentes på forhånd; kopiering før det er hentet går en annen vei.
      await t.idle();
      const result = await t.page.evaluate(
        ([type, text]) => {
          const data = new DataTransfer();
          if (text !== null) data.setData("text/plain", text);
          const target = document.querySelector(".sheet-editor");
          target.dispatchEvent(
            new ClipboardEvent(type, { clipboardData: data, bubbles: true, cancelable: true }),
          );
          return data.getData("text/plain");
        },
        [type, text ?? null],
      );
      await t.idle();
      return result;
    };
    await cell("B1").click();
    const wanted = "2";
    const taken = await t.until(async () => (await clipboard("copy")) || false, "kopien");
    assert.equal(taken, wanted);
    await cell("B2").click();
    await clipboard("paste", taken);
    // Innliming fra arket selv flytter referansene.
    await t.until(async () => (await copy("B2", true)) === "=A2*2", "den flyttede formelen");
    await shows("B2", "10");
    // Tekst utenfra limes inn som den står.
    await cell("D1").click();
    // Et tall med desimalkomma blir tekst, med en forklaring og en knapp som gjør det om.
    await clipboard("paste", "x\ty\r\n1,5\t2\r\n");
    await expect("D1:E2", "x\ty\n1,5\t2");
    await t.page.getByText("Celler med desimalkomma er satt inn som tekst: 1.").waitFor();
    await t.press(t.page.getByRole("button", { name: "Gjør om til tall med punktum" }));
    await expect("D1:E2", "x\ty\n1.5\t2");

    await menu("A1", "Sett inn rad over");
    await expect("A1:B3", "\t\n1\t2\n5\t10");
    assert.equal(await copy("B2", true), "=A2*2");
    await menu("A1", "Slett rad");
    await expect("A1:B2", "1\t2\n5\t10");

    const before = await cell("B1").boundingBox();
    const grip = await t.page.locator(".sheet-columns .sheet-resize").first().boundingBox();
    await t.page.mouse.move(grip.x + grip.width / 2, grip.y + grip.height / 2);
    await t.page.mouse.down();
    await t.page.mouse.move(grip.x + grip.width / 2 + 40, grip.y + grip.height / 2, { steps: 4 });
    await t.page.mouse.up();
    await t.until(async () => (await cell("B1").boundingBox()).x === before.x + 40, "bredden");
    assert.deepEqual((await t.rpc("sheet_view", { row: 0, rows: 1, col: 0, cols: 1 })).widths, [
      [0, 126],
    ]);
  });

  it("holder rutenettet virtuelt og flytter utsnittet til cellen", async () => {
    await open();
    const rows = Array.from({ length: 3000 }, (_, i) => String(i + 1)).join("\n");
    await paste("A1", rows);
    assert.ok((await t.page.locator(".sheet-cell").count()) < 3000);
    await goTo("A3000");
    await shows("A3000", "3000");
    assert.equal(await cell("A1").count(), 0);
    await key("Control+ArrowUp");
    await shows("A1", "1");
  });

  it("leser CSV med semikolon, skriver med komma og punktum, og lagrer arket i dokumentet", async () => {
    writeFileSync(join(t.work, "inn.csv"), "navn;verdi\r\npi;3.14\r\n");
    await open();
    const tools = t.page.getByRole("toolbar", { name: "Regnearkverktøy" });
    await t.rpc("test_set_dialog_path", { name: "inn.csv" });
    await tools.getByRole("button", { name: "Importer CSV" }).click();
    await shows("B2", "3.14");
    await t.rpc("test_set_dialog_path", { name: "ut.csv" });
    await tools.getByRole("button", { name: "Eksporter CSV" }).click();
    // Filen leses først når kommandoen er ferdig, så den ikke leses halvskrevet.
    await t.until(() => existsSync(join(t.work, "ut.csv")), "filen");
    const written = readFileSync(join(t.work, "ut.csv"), "utf8");
    assert.equal(written, "﻿navn,verdi\r\npi,3.14\r\n");

    await t.rpc("test_set_dialog_path", { name: "ark.skcas" });
    assert.equal((await t.rpc("save", {})).done, true);
    await t.rpc("new_document");
    assert.equal(await copy("A1:B2"), "\t\n\t");
    await t.rpc("open", {});
    assert.equal(await copy("A1:B2"), "navn\tverdi\npi\t3.14");
  });

  it("lager verditabell for f(x) = x^2 og følger glidere", async () => {
    await t.type("f(x) = x^2");
    await t.typeWithSliders("g(x) = a x");
    await panel("Verditabell");
    const table = t.page.getByRole("table", { name: "Verditabell" });
    const rows = () =>
      table
        .locator("tbody tr")
        .evaluateAll((all) =>
          all.map((row) => [...row.children].map((c) => c.textContent).join(" ")),
        );
    const expectRows = (wanted, what) =>
      t.until(async () => JSON.stringify(await rows()) === JSON.stringify(wanted), what);
    await t.page.getByRole("textbox", { name: "Start" }).fill("-2");
    await t.page.getByRole("textbox", { name: "Slutt" }).fill("2");
    await expectRows(["-2 4 -2", "-1 1 -1", "0 0 0", "1 1 1", "2 4 2"], "tabellen");
    const a = await t.named("a");
    await t.rpc("set_slider", { id: a.id, value: 3, gesture: null });
    // Glideren flyttes utenom grensesnittet; en ny verdi i feltet henter tabellen på nytt.
    await t.page.getByRole("textbox", { name: "Steg" }).fill("2");
    await expectRows(["-2 4 -6", "0 0 0", "2 4 6"], "glideren");
    await t.page.getByRole("checkbox", { name: "g(x)" }).uncheck();
    await expectRows(["-2 4", "0 0", "2 4"], "bare f");
  });

  it("oppdaterer regnearket og tabellen mens glideren flyttes", async () => {
    await t.type("fart := 2");
    await t.type("g(x) = fart x");
    await open();
    await cell("A1").click();
    await t.page.keyboard.type("=fart*10");
    await key("Enter");
    await shows("A1", "20");
    await panel("Verditabell");
    const table = t.page.getByRole("table", { name: "Verditabell" });
    const last = () => table.locator("tbody tr").last().locator("td").textContent();
    await t.until(async () => (await last()) === "10", "g(5) = 10");
    // Glideren står i Utforsk; regnearket og tabellen følger den når de kommer fram igjen.
    await panel("Utforsk");
    await t.page.getByRole("slider", { name: "Glider fart" }).fill("3");
    await panel("Verditabell");
    await t.until(async () => (await last()) === "15", "g(5) = 15");
    await open();
    await shows("A1", "30");
  });

  it("tegner punktene i den manuelle tabellen", async () => {
    await panel("Verditabell");
    await t.page.getByRole("button", { name: "Punkter", exact: true }).click();
    const field = (axis, row) => t.page.getByRole("textbox", { name: `${axis} i rad ${row}` });
    await field("x", 1).fill("1");
    await field("y", 1).fill("2.5");
    await field("y", 1).press("Enter");
    const list = await t.until(async () => (await t.named("liste1")) ?? false, "listen");
    assert.deepEqual(await points(list.id), [[1, 2.5]]);
    await field("x", 2).fill("-2");
    await field("y", 2).fill("1");
    await field("y", 2).press("Enter");
    await t.until(async () => (await points(list.id)).length === 2, "to punkter");
    await t.page.getByRole("button", { name: "Fjern rad 1" }).click();
    await t.until(async () => (await points(list.id)).length === 1, "ett punkt");
    // Angring i dokumentet vises i tabellen.
    await t.page.locator("header").getByRole("button", { name: "Angre" }).click();
    await t.until(async () => (await field("x", 1).inputValue()) === "1", "angringen");
  });
});
