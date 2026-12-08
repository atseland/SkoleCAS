import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";
import { EXAM_SKIP } from "./exam-off.mjs";

let t;

describe("Innstillinger, eksport og eksamensmodus", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const value = async (name) => (await t.named(name)).decimalValue?.text;


  /** Endre innstillinger gjennom dialogen. */
  async function settings(tab, change) {
    await t.menu("Innstillinger …");
    const box = t.dialog("Innstillinger");
    await box.getByRole("tab", { name: tab }).click();
    await change(box);
    await box.getByRole("button", { name: "Bruk", exact: true }).click();
    await t.closed(box);
  }
  const choose = (box, label, option) =>
    box.getByRole("combobox", { name: label, exact: true }).selectOption({ label: option });

  /** Egenskapsdialogen til objektet i algebrafeltet. */
  async function properties(name) {
    await t.idle();
    const { text } = await t.named(name);
    await t.page.getByRole("button", { name: `Meny for ${text}` }).click();
    await t.page.getByRole("menuitem", { name: "Egenskaper …" }).click();
    const box = t.properties();
    await box.waitFor();
    await t.idle();
    return box;
  }


  it("avrunder verdiene som vises", async () => {
    await t.type("a = 2/3");
    assert.equal(await value("a"), "0.6666666667");
    await settings("Regning", async (box) => {
      await choose(box, "Avrunding", "Antall desimaler");
      await box.getByRole("spinbutton", { name: "Antall" }).fill("3");
    });
    assert.equal(await value("a"), "0.667");
    const row = t.page.locator("[data-row]").first();
    await t.until(async () => (await row.innerText()).includes("0.667"), "avrundingen i raden");
    assert.ok(!(await row.innerText()).includes("0.6666"));
    assert.equal((await t.rpc("document_state")).dirty, true);
  });

  it("Svar som: Desimal gir desimalsvar i CAS-radene, og valget følger dokumentet", async () => {
    await settings("Regning", async (box) => {
      await choose(box, "Svar som", "Desimal");
      await choose(box, "Avrunding", "Antall desimaler");
      await box.getByRole("spinbutton", { name: "Antall" }).fill("3");
    });
    assert.equal((await t.rpc("view_state")).settings.answerForm, "decimal");
    const row = await t.rpc("cas_eval", { row: 1, text: "4 + 2*sqrt(13)", mode: "exact" });
    assert.deepEqual(row.row.result.map((l) => [l.sign, l.value.text]), [["approx", "11.211"]]);
    assert.equal(row.row.alternate, true);
  });

  it("regner sin(30) = 0.5 i gradmodus, også i CAS og kalkulatoren", async () => {
    await t.type("b = sin(30)");
    assert.notEqual(await value("b"), "0.5");
    await settings("Regning", (box) => choose(box, "Vinkelenhet", "Grader overalt"));
    assert.equal(await value("b"), "0.5");
    const row = await t.rpc("cas_eval", { row: 1, text: "sin(30)", mode: "exact" });
    assert.equal(row.row.output.text, "1/2");

    // Kalkulatoren følger dokumentets vinkelenhet.
    await t.app("Kalkulator");
    await t.page.getByRole("button", { name: "Grader", exact: true, pressed: true }).waitFor();
    const field = t.page.getByRole("combobox", { name: "Regnestykke" });
    await field.fill("sin(30)");
    await field.press("Enter");
    await t.page.locator('output[data-exact="1/2"]').waitFor();
  });

  it("Bruk uten endringer merker ikke dokumentet som endret", async () => {
    assert.equal((await t.rpc("document_state")).dirty, false);
    await t.menu("Innstillinger …");
    const box = t.dialog("Innstillinger");
    await box.getByRole("button", { name: "Bruk", exact: true }).click();
    await t.closed(box);
    assert.equal((await t.rpc("document_state")).dirty, false);
  });

  it("skjuler arbeidsområder i toppfeltet, men minst ett blir stående", async () => {
    const hide = async (names, shown) => {
      await t.menu("Innstillinger …");
      const box = t.dialog("Innstillinger");
      for (const name of names) await box.getByRole("checkbox", { name, exact: true })[shown ? "check" : "uncheck"]();
      await box.getByRole("button", { name: "Bruk", exact: true }).click();
      await t.closed(box);
    };
    await hide(["Regneark", "Python"], false);
    try {
      await t.tabs().getByRole("tab", { name: "Regneark", exact: true }).waitFor({ state: "detached" });
      assert.deepEqual((await t.rpc("app_settings")).hiddenApps.sort(), ["python", "sheet"]);
      // Alle unntatt ett er av; den siste kan ikke slås av.
      await t.menu("Innstillinger …");
      const box = t.dialog("Innstillinger");
      for (const name of ["Graf", "Geometri", "3D", "Sannsynlighet", "Kalkulator"]) {
        await box.getByRole("checkbox", { name, exact: true }).uncheck();
      }
      await box.getByRole("checkbox", { name: "CAS", exact: true }).dispatchEvent("click");
      assert.equal(await box.getByRole("checkbox", { name: "CAS", exact: true }).isChecked(), true);
      await box.getByRole("button", { name: "Avbryt" }).click();
      await t.closed(box);
    } finally {
      await hide(["Regneark", "Python"], true);
    }
    await t.tabs().getByRole("tab", { name: "Regneark", exact: true }).waitFor();
  });

  it("bildetekst skrevet i Egenskaper kommer med når dokumentet lagres", async () => {
    await t.type("A = (1, 2)");
    const box = await properties("A");
    await box.getByRole("textbox", { name: "Bildetekst" }).fill("skrevet, ikke forlatt");
    // Feltet beholder fokus; lagring skal likevel ta med teksten.
    await t.rpc("test_set_dialog_path", { name: "bildetekst.skcas" });
    await t.page.keyboard.press("Control+s");
    await t.until(async () => (await t.page.title()) === "bildetekst – SkoleCAS", "lagringen");
    const [a] = await t.rpc("object_props", { ids: [(await t.named("A")).id] });
    assert.equal(a.caption, "skrevet, ikke forlatt");
  });

  it("Esc på tilbakeknappen lukker Egenskaper", async () => {
    await t.type("A = (1, 2)");
    const box = await properties("A");
    await t.page.getByRole("button", { name: "Utforsk" }).first().focus();
    await t.page.keyboard.press("Escape");
    await box.waitFor({ state: "detached" });
  });

  it("skjules arbeidsområdet som er framme, går visningen til første synlige fane", async () => {
    await t.app("Regneark");
    await t.menu("Innstillinger …");
    const box = t.dialog("Innstillinger");
    await box.getByRole("checkbox", { name: "Regneark", exact: true }).uncheck();
    await box.getByRole("button", { name: "Bruk", exact: true }).click();
    await t.closed(box);
    try {
      await t.tabs().getByRole("tab", { name: "Regneark", exact: true }).waitFor({ state: "detached" });
      const active = await t.tabs().getByRole("tab", { selected: true }).innerText();
      assert.notEqual(active.trim(), "Regneark");
    } finally {
      await t.menu("Innstillinger …");
      const again = t.dialog("Innstillinger");
      await again.getByRole("checkbox", { name: "Regneark", exact: true }).check();
      await again.getByRole("button", { name: "Bruk", exact: true }).click();
      await t.closed(again);
    }
  });

  it("husker språk og skriftstørrelse i appen", async () => {
    await t.menu("Innstillinger …");
    const box = t.dialog("Innstillinger");
    await box.getByRole("tab", { name: "Lesing og syn" }).click();
    await choose(box, "Skriftstørrelse", "18 px");
    await box.getByRole("tab", { name: "Generelt" }).click();
    await choose(box, "Språk i appen", "Nynorsk");
    // Språket virker straks, så dialogen heter nå det den heter på nynorsk.
    const renamed = t.dialog("Innstillingar");
    await renamed.getByRole("button", { name: "Bruk", exact: true }).click();
    await t.closed(renamed);
    await t.until(async () => {
      const saved = await t.rpc("app_settings");
      return saved.language === "nn" && saved.fontSize === 18;
    }, "appens valg");
    await t.page.evaluate(() => localStorage.clear());
    await t.reload();
    await t.page.getByRole("button", { name: "Arkiv" }).waitFor();
    await t.until(
      () => t.page.evaluate(() => document.documentElement.lang === "nn"),
      "nynorsk etter omlasting",
    );
    const zoom = await t.page.evaluate(() => Number(document.documentElement.style.zoom));
    assert.ok(Math.abs(zoom - 18 / 14) < 1e-3, `zoom ${zoom}`);
  });

  it("eksporterer SVG med funksjonsgrafen, PNG og tekstfiler", async () => {
    await t.type("f(x) = x^2");
    const { id } = await t.named("f");
    await t.rpc("cas_eval", { row: 1, text: "1 + 1", mode: "exact" });

    await t.menu("Eksporter …");
    const box = t.dialog("Eksporter");
    const press = (name) => () => box.getByRole("button", { name }).click();
    const svg = String(await t.written("bilde.svg", press("Lagre SVG …")));
    assert.ok(svg.startsWith("<svg "));
    assert.match(svg, new RegExp(`<path d="M[^"]+L[^"]+" fill="none"[^>]* data-object="${id}"/>`));

    const png = await t.written("bilde.png", press("Lagre PNG …"));
    assert.equal(png.subarray(1, 4).toString(), "PNG");
    const shown = await t.canvas().boundingBox();
    // Standardoppløsningen er 2×; bredden står i IHDR.
    assert.ok(Math.abs(png.readUInt32BE(16) - 2 * shown.width) <= 2, `${png.readUInt32BE(16)}`);

    await box.getByRole("button", { name: "4×", exact: true }).click();
    await box.getByRole("checkbox", { name: "Gjennomsiktig bakgrunn" }).check();
    const large = await t.written("stor.png", press("Lagre PNG …"));
    assert.ok(Math.abs(large.readUInt32BE(16) - 4 * shown.width) <= 4);

    const markdown = String(await t.written("rader.md", press("CAS-rader som Markdown …")));
    assert.match(markdown, /\| 1 \| 1 \+ 1 \|/);
    const csv = String(await t.written("objekter.csv", press("Objekter som CSV …")));
    assert.match(csv, /^name,kind,definition/);

    // Utklippstavlen byttes ut, så testen aldri rører brukerens.
    await t.page.evaluate(() => {
      navigator.clipboard.write = async (items) => {
        window.copiedTypes = items.flatMap((i) => i.types);
        await items[0].getType("image/png");
      };
    });
    await box.getByRole("button", { name: "Kopier bildet" }).click();
    await box.getByText("Kopiert til utklippstavlen.").waitFor();
    assert.deepEqual(await t.page.evaluate(() => window.copiedTypes), ["image/png"]);
  });

  it("viser utskriftsvisningen med grafikk og objekter", async () => {
    await t.type("f(x) = x + 1");
    await t.menu("Skriv ut …");
    const view = t.dialog("Utskrift");
    await view.getByRole("img", { name: "Grafikk" }).waitFor();
    assert.equal(await view.locator("li").count(), 1);
    await t.page.keyboard.press("Escape");
    await t.closed(view);
  });

  it("lagrer utsnitt og paneler med dokumentet", async () => {
    // Et bytte av appens valg i et urørt dokument må ikke stoppe lagringen av utsnittet.
    await t.chooseTheme("Mørkt");
    await t.until(async () => (await t.rpc("app_settings")).theme !== null, "appens valg");
    await t.app("Geometri");
    await t.page.getByRole("button", { name: "Punkt", exact: true }).waitFor();
    const centre = async () => {
      const bounds = (await t.rpc("view_state")).graphics;
      return bounds && [(bounds.xmin + bounds.xmax) / 2, (bounds.ymin + bounds.ymax) / 2];
    };
    // Dra bakgrunnen to enheter mot høyre og én ned: midten flytter seg motsatt vei.
    await t.drag([3, 2], [5, 1]);
    const moved = await t.until(async () => {
      const at = await centre();
      return at && Math.abs(at[0] + 2) < 0.1 && Math.abs(at[1] - 1) < 0.1 && at;
    }, "at utsnittet sendes");
    await t.rpc("eval_input", { text: "A = (1, 1)" });
    await t.rpc("test_set_dialog_path", { name: "utsnitt.skcas" });
    await t.page.keyboard.press("Control+s");
    await t.until(async () => (await t.page.title()) === "utsnitt – SkoleCAS", "lagringen");

    await t.menu("Ny");
    await t.until(async () => (await t.objects()).length === 0, "et tomt dokument");
    await t.until(async () => {
      const at = await centre();
      return at && Math.abs(at[0]) < 1e-6 && Math.abs(at[1]) < 1e-6;
    }, "utgangsutsnittet");
    await t.app("Graf");

    await t.page.keyboard.press("Control+o");
    await t.until(async () => (await t.objects()).length === 1, "åpningen");
    // Delappen og utsnittet kommer tilbake.
    await t.tabs().getByRole("tab", { name: "Geometri", exact: true, selected: true }).waitFor();
    // Koordinatene regnes ut når pekeren flyttes, så utsnittet må være på plass først.
    await t.idle();
    const box = await t.canvas().boundingBox();
    await t.page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    const readout = t.page.locator(".coordinates");
    await t.until(async () => {
      const [x, y] = (await readout.innerText()).replace(/[()]/g, "").split(",").map(Number);
      return Math.abs(x - moved[0]) < 0.1 && Math.abs(y - moved[1]) < 0.1;
    }, "det lagrede utsnittet i visningen");
  });

  it("skjuler objekter etter vilkår og endrer flere samtidig", async () => {
    await t.type("A = (1, 1)");
    await t.type("B = (2, 1)");
    await t.type("k = 1");
    let box = await properties("A");
    await box.getByRole("tab", { name: "Avansert" }).click();
    await box.getByRole("textbox", { name: "Vis bare når" }).fill("k > 2");
    await box.getByRole("button", { name: "Ferdig", exact: true }).click();
    await box.waitFor({ state: "detached" });
    assert.equal((await t.drawn("A")).length, 0);
    await t.rpc("set_slider", { id: (await t.named("k")).id, value: 3, gesture: null });
    assert.equal((await t.drawn("A", "point")).length, 1);

    // Et ugyldig vilkår meldes, og dialogen blir stående.
    box = await properties("B");
    await box.getByRole("tab", { name: "Avansert" }).click();
    await box.getByRole("textbox", { name: "Vis bare når" }).fill("Q(1) > 2");
    await box.getByRole("textbox", { name: "Vis bare når" }).press("Tab");
    await box.getByRole("alert").waitFor();
    // «Ferdig» lukker ikke mens motoren avviser endringen; utkastet blir stående.
    await box.getByRole("button", { name: "Ferdig" }).click();
    await t.idle();
    await box.getByRole("alert").waitFor();
    assert.equal(await box.getByRole("textbox", { name: "Vis bare når" }).inputValue(), "Q(1) > 2");
    await box.getByRole("textbox", { name: "Vis bare når" }).fill("");
    await box.getByRole("button", { name: "Ferdig" }).click();
    await box.waitFor({ state: "detached" });

    // Cmd på macOS og Ctrl ellers merker objekter, også med klikk på definisjonen.
    const rows = t.page.locator("[data-row] .definition");
    await rows.nth(0).click({ modifiers: ["ControlOrMeta"] });
    await rows.nth(1).click({ modifiers: ["ControlOrMeta"] });
    box = await properties("B");
    await t.properties("Egenskaper for 2 objekter").waitFor();
    await box.getByRole("tab", { name: "Utseende" }).click();
    await choose(box, "Punktmerke", "Kryss");
    await box.getByRole("button", { name: "Ferdig", exact: true }).click();
    await box.waitFor({ state: "detached" });
    for (const name of ["A", "B"]) assert.equal((await t.drawn(name, "marker")).length, 1, name);
    // Egne farger vises også på merket i algebrafeltet.
    await t.rpc("update_object", { ids: [(await t.named("B")).id], patch: { color: "#123456" } });
    await t.reload();
    const dot = t.page.getByRole("button", { name: `Skjul ${(await t.named("B")).text}` });
    // Merket er en figur med fargen som strek (kryss, ring) eller fyll.
    const colours = await dot.evaluate((e) => {
      const shape = getComputedStyle(e.querySelector("svg > :not(title)"));
      return [shape.stroke, shape.fill];
    });
    assert.ok(colours.includes("rgb(18, 52, 86)"), colours.join(" | "));
    // Vilkåret på A er beholdt.
    const [a] = await t.rpc("object_props", { ids: [(await t.named("A")).id] });
    assert.equal(a.condition, "k > 2");
  });

  it("skraverer ulikheter", async () => {
    await t.type("y < 2x + 1");
    await t.type("x^2 + y^2 <= 4");
    const all = await t.objects();
    for (const [index, dashed] of [
      [0, true],
      [1, false],
    ]) {
      const items = await t.drawn(all[index].name);
      const region = items.find((i) => i.type === "region");
      assert.ok(region.rings.length > 0 && region.style.fillOpacity > 0, all[index].text);
      const border = items.find((i) => i.type === "polyline");
      assert.equal(border.style.dash !== null, dashed, all[index].text);
    }
    // Skraveringen er malt på lerretet: et punkt inni skiven er ikke hvitt.
    await t.idle();
    const pixel = await t.canvas().evaluate((canvas) => {
      const ratio = canvas.width / canvas.clientWidth;
      const at = [canvas.clientWidth / 2 + 0.5 * 60, canvas.clientHeight / 2 + 0.5 * 60];
      return [...canvas.getContext("2d").getImageData(at[0] * ratio, at[1] * ratio, 1, 1).data];
    });
    assert.ok(pixel[3] > 0, `${pixel}`);
  });

  it("tegner tekster og glidere i grafikkfeltet, og glideren kan dras", async () => {
    await t.type('Tekst("Hei", (1, 2))');
    await t.type('LaTeX("\\\\frac{1}{2}", (-2, -1))');
    await t.type("k = 1");
    const kinds = (await t.drawList()).filter((i) => i.type === "textBox").map((i) => i.latex);
    assert.deepEqual(kinds, [false, true]);
    await t.page.locator(".graphics-texts math").waitFor();

    const box = await properties("k");
    await box.getByRole("checkbox", { name: "Vis glideren i grafikkfeltet" }).check();
    await box.getByRole("button", { name: "Ferdig", exact: true }).click();
    await box.waitFor({ state: "detached" });
    const [widget] = await t.drawn("k", "slider");
    assert.equal(widget.text, "k = 1");

    // Dra knotten helt til høyre: glideren går fra −5 til 5 over 140 piksler.
    await t.idle();
    const canvas = await t.canvas().boundingBox();
    const view = (await t.rpc("view_state")).graphics;
    const scale = canvas.width / (view.xmax - view.xmin);
    const x = canvas.x + (widget.pos[0] - view.xmin) * scale;
    const y = canvas.y + (view.ymax - widget.pos[1]) * scale;
    await t.page.mouse.move(x + 0.6 * 140, y);
    await t.page.mouse.down();
    await t.page.mouse.move(x + 200, y, { steps: 5 });
    await t.page.mouse.up();
    await t.until(async () => (await t.named("k")).slider.value === 5, "glideren i feltet");
  });

  it("kjører eksamensmodus med banner, sperrer og logg", { skip: EXAM_SKIP }, async () => {
    await t.type("a = 1");
    await t.rpc("test_set_dialog_path", { name: "før.skcas" });
    await t.page.keyboard.press("Control+s");
    await t.until(async () => !(await t.rpc("document_state")).dirty, "lagringen");

    const requests = [];
    const record = (request) => requests.push(request.url());
    t.page.on("request", record);

    await t.menu("Start eksamensmodus …");
    await t.dialog("Starte eksamensmodus?")
      .getByRole("button", { name: "Start eksamensmodus" })
      .click();
    const banner = t.page.getByRole("region", { name: "Eksamensmodus" });
    await banner.waitFor();
    await t.page.locator(".exam-frame").waitFor({ state: "attached" });
    // Eksamen laster siden på nytt.
    await t.idle();
    assert.equal((await t.objects()).length, 0);
    // Eksamen starter i CAS, også når dokumentet før lå i Graf.
    await t.tabs().getByRole("tab", { name: "CAS", exact: true, selected: true }).waitFor();
    await t.app("Graf");

    // Eksisterende filer kan verken velges i menyen eller åpnes gjennom motoren.
    await t.page.getByRole("button", { name: /^Arkiv:/ }).click();
    assert.equal(await t.page.getByRole("menuitem", { name: /^Åpne/ }).count(), 0);
    await t.page.keyboard.press("Escape");
    await assert.rejects(t.rpc("open", { path: null }), /eksamensmodus/);
    assert.deepEqual(await t.rpc("recent_files"), []);
    await assert.rejects(t.rpc("sheet_import_csv", { cell: "A1" }), /eksamensmodus/);

    // Fokus som flytter seg inne på siden, telles ikke; vinduet som mister fokus, gjør det.
    await t.type("c = 12");
    assert.equal((await t.rpc("exam_status")).focusLosses, 0);
    await t.page.evaluate(() => window.dispatchEvent(new Event("blur")));
    await t.until(async () => (await t.rpc("exam_status")).focusLosses === 1, "tapt fokus");
    await t.page.evaluate(() => window.dispatchEvent(new Event("focus")));
    await banner.getByText("Fokus tapt: 1").waitFor();
    await t.page.getByRole("alert").getByText(/mistet fokus/).waitFor();

    // Bare tekst kopiert inne i appen kan limes inn.
    const paste = (text) =>
      t.page.getByRole("combobox", { name: "Inntasting" }).evaluate((field, text) => {
        const data = new DataTransfer();
        data.setData("text/plain", text);
        const event = new ClipboardEvent("paste", {
          clipboardData: data,
          bubbles: true,
          cancelable: true,
        });
        field.dispatchEvent(event);
        return event.defaultPrevented;
      }, text);
    assert.equal(await paste("fra et annet program"), true);
    await t.page.getByRole("combobox", { name: "Inntasting" }).evaluate((field) => {
      field.value = "sin(x)";
      field.focus();
      field.select();
      field.dispatchEvent(new ClipboardEvent("copy", { bubbles: true }));
      field.value = "";
      field.dispatchEvent(new InputEvent("input", { bubbles: true }));
    });
    assert.equal(await paste("sin(x)"), false);
    await t.until(async () => (await t.rpc("exam_status")).pasteBlocked === 1, "sperren");

    // En omlasting avslutter ikke eksamen. I nettleseren melder siden seg skjult idet den forlates,
    // og om det rekker å bli loggført som tapt fokus, er tilfeldig; appens vindu gjør ikke det.
    await t.page.evaluate(() => Object.defineProperty(document, "hidden", { get: () => false }));
    await t.reload();
    await banner.waitFor();

    await banner.getByRole("button", { name: "Avslutt eksamensmodus" }).click();
    await t.dialog("Avslutte eksamensmodus?")
      .getByRole("button", { name: "Avslutt eksamensmodus" })
      .click();
    const done = t.dialog("Eksamensmodus er avsluttet");
    await done.waitFor();
    await t.closed(banner);
    const log = String(
      await t.written("logg.txt", () => done.getByRole("button", { name: "Lagre logg …" }).click()),
    );
    assert.match(log, /Fokus tapt: 1/);
    assert.match(log, /Stoppede innlimninger: 1/);
    await done.getByRole("button", { name: "Lukk" }).click();
    await t.closed(done);

    // Alt som ble hentet under eksamen, kom fra appen selv.
    t.page.off("request", record);
    const outside = requests.filter((u) => !u.startsWith(t.url) && !u.startsWith("data:"));
    assert.deepEqual(outside, []);
    assert.equal(await t.page.locator(".exam-frame").count(), 0);
  });
});
