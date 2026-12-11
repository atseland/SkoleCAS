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

  /** Egenskapsdialogen til objektet, åpnet fra CAS-raden som definerer det. */
  async function properties(name) {
    await t.idle();
    const row = (await t.casRows()).findIndex((r) => r.defines === name) + 1;
    assert.ok(row > 0, `ingen CAS-rad definerer ${name}`);
    return t.casProperties(row);
  }

  it("avrunder verdiene som vises, og Svar som: Desimal settes i dialogen", async () => {
    await t.type("a = 2/3");
    assert.equal(await value("a"), "0.6666666667");
    await settings("Regning", async (box) => {
      await choose(box, "Svar som", "Desimal");
      await choose(box, "Avrunding", "Antall desimaler");
      await box.getByRole("spinbutton", { name: "Antall" }).fill("3");
    });
    assert.equal((await t.rpc("view_state")).settings.answerForm, "decimal");
    assert.equal(await value("a"), "0.667");
    const row = t.casLine(1);
    await t.until(async () => (await row.innerText()).includes("0.667"), "avrundingen i raden");
    assert.ok(!(await row.innerText()).includes("0.6666"));
    assert.equal((await t.rpc("document_state")).dirty, true);
  });

  it("regner sin(30) = 0.5 i gradmodus, også i CAS og kalkulatoren", async () => {
    await t.type("b = sin(30)");
    assert.notEqual(await value("b"), "0.5");
    await settings("Regning", (box) => choose(box, "Vinkelenhet", "Grader overalt"));
    assert.equal(await value("b"), "0.5");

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
      for (const name of names)
        await box.getByRole("checkbox", { name, exact: true })[shown ? "check" : "uncheck"]();
      await box.getByRole("button", { name: "Bruk", exact: true }).click();
      await t.closed(box);
    };
    await hide(["Regneark", "Python"], false);
    try {
      await t
        .tabs()
        .getByRole("tab", { name: "Regneark", exact: true })
        .waitFor({ state: "detached" });
      assert.deepEqual((await t.rpc("app_settings")).hiddenApps.sort(), ["python", "sheet"]);
      // Alle unntatt ett er av; den siste kan ikke slås av.
      await t.menu("Innstillinger …");
      const box = t.dialog("Innstillinger");
      for (const name of ["3D", "Sannsynlighet", "Kalkulator"]) {
        await box.getByRole("checkbox", { name, exact: true }).uncheck();
      }
      await box.getByRole("checkbox", { name: "2D", exact: true }).dispatchEvent("click");
      assert.equal(await box.getByRole("checkbox", { name: "2D", exact: true }).isChecked(), true);
      await box.getByRole("button", { name: "Avbryt" }).click();
      await t.closed(box);
    } finally {
      await hide(["Regneark", "Python"], true);
    }
    await t.tabs().getByRole("tab", { name: "Regneark", exact: true }).waitFor();
  });

  // I 3D, der Egenskaper før var en visning i Utforsk; nå er det dialogen fra CAS-raden, som i planet.
  // Ctrl+S rett fra dialogen testes i document-state.test.mjs; her lukkes den med «Ferdig» først.
  it("bildetekst skrevet i Egenskaper kommer med når dokumentet lagres", async () => {
    await t.app("3D");
    await t.type("A = (1, 2, 3)");
    const box = await properties("A");
    await box.getByRole("textbox", { name: "Bildetekst" }).fill("skrevet, ikke forlatt");
    // Feltet har ikke mistet fokus før «Ferdig»; teksten skal likevel med.
    await box.getByRole("button", { name: "Ferdig" }).click();
    await t.closed(box);
    await t.rpc("test_set_dialog_path", { name: "bildetekst.skcas" });
    await t.page.keyboard.press("Control+s");
    await t.until(async () => (await t.page.title()) === "bildetekst – SkoleCAS", "lagringen");
    const [a] = await t.rpc("object_props", { ids: [(await t.named("A")).id] });
    assert.equal(a.caption, "skrevet, ikke forlatt");
  });

  // Dialogen har ingen tilbakeknapp (den hørte til visningen i Utforsk); Escape lukker den og tar
  // med det som er skrevet.
  it("Esc lukker Egenskaper og beholder det som er skrevet", async () => {
    await t.app("3D");
    await t.type("A = (1, 2, 3)");
    const box = await properties("A");
    await box.getByRole("textbox", { name: "Bildetekst" }).fill("med Esc");
    await t.page.keyboard.press("Escape");
    await t.closed(box);
    const [a] = await t.rpc("object_props", { ids: [(await t.named("A")).id] });
    assert.equal(a.caption, "med Esc");
  });

  it("skjules arbeidsområdet som er framme, går visningen til første synlige fane", async () => {
    await t.app("Regneark");
    await t.menu("Innstillinger …");
    const box = t.dialog("Innstillinger");
    await box.getByRole("checkbox", { name: "Regneark", exact: true }).uncheck();
    await box.getByRole("button", { name: "Bruk", exact: true }).click();
    await t.closed(box);
    try {
      await t
        .tabs()
        .getByRole("tab", { name: "Regneark", exact: true })
        .waitFor({ state: "detached" });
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

  // Solid 2-grunnlaget S2: et språk som bare er husket i nettleseren, sendes til motoren ved oppstart.
  it("sender et språk som bare er husket i nettleseren, til motoren ved oppstart", async () => {
    assert.equal(
      (await t.rpc("app_settings")).language ?? null,
      null,
      "motoren kjenner ikke noe språk",
    );
    await t.page.evaluate(() => localStorage.setItem("skolecas.language", "nn"));
    await t.reload();
    await t.until(
      async () => (await t.rpc("app_settings")).language === "nn",
      "språket lagret i motoren",
    );
    assert.equal(await t.page.evaluate(() => document.documentElement.lang), "nn");
  });

  // Lesemodus og storskjerm står som attributter på roten, både ved oppstart og etter et bytte.
  it("setter data-dysleksi og data-storskjerm på roten fra appens valg", async () => {
    const attributes = () =>
      t.page.evaluate(() => [
        document.documentElement.hasAttribute("data-dysleksi"),
        document.documentElement.hasAttribute("data-storskjerm"),
      ]);
    assert.deepEqual(await attributes(), [false, false]);
    const saved = await t.rpc("app_settings");
    await t.rpc("set_app_settings", { settings: { ...saved, dyslexia: true, largeScreen: true } });
    await t.reload();
    await t.until(async () => (await attributes()).every(Boolean), "attributtene ved oppstart");
    await t.menu("Innstillinger …");
    const box = t.dialog("Innstillinger");
    await box.getByRole("tab", { name: "Lesing og syn" }).click();
    const large = box.getByRole("switch", { name: "Storskjerm", exact: true });
    assert.equal(await large.getAttribute("aria-checked"), "true");
    await large.click();
    await box.getByRole("button", { name: "Bruk", exact: true }).click();
    await t.closed(box);
    await t.until(
      async () => JSON.stringify(await attributes()) === "[true,false]",
      "storskjerm av",
    );
    assert.equal((await t.rpc("app_settings")).largeScreen, false);
  });

  it("eksporterer SVG med funksjonsgrafen, PNG og tekstfiler", async () => {
    await t.type("f(x) = x^2");
    const { id } = await t.named("f");
    // Rad 1 er f; regnestykket står på rad 2.
    await t.rpc("cas_eval", { row: 2, text: "1 + 1", mode: "exact" });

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
    assert.match(markdown, /\| 2 \| 1 \+ 1 \|/);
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
    // f står bare som CAS-rad: objekter en rad eier, listes ikke for seg (E4).
    assert.equal(await view.locator("ul > li").count(), 0);
    assert.equal(await view.locator("ol > li").count(), 1);
    await t.page.keyboard.press("Escape");
    await t.closed(view);
  });

  it("lagrer utsnitt og paneler med dokumentet", async () => {
    // Et bytte av appens valg i et urørt dokument må ikke stoppe lagringen av utsnittet.
    await t.chooseTheme("Mørkt");
    await t.until(async () => (await t.rpc("app_settings")).theme !== null, "appens valg");
    // Visning står over grafikken. Før lukket byttet til Geometri den; CAS er allerede framme.
    await t.page.keyboard.press("Escape");
    await t.page.getByRole("dialog", { name: "Visning" }).waitFor({ state: "detached" });
    await t.show("Verktøy");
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
    // En annen delapp, så åpningen må hente CAS tilbake (før: lagret i Geometri, byttet til Graf).
    await t.app("Kalkulator");

    await t.page.keyboard.press("Control+o");
    await t.until(async () => (await t.objects()).length === 1, "åpningen");
    // Delappen og utsnittet kommer tilbake.
    await t.tabs().getByRole("tab", { name: "2D", exact: true, selected: true }).waitFor();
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

  it("skjuler objekter etter vilkår", async () => {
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

    // Fargen på prikken i Utforsk (merket med objektets farge) finnes ikke på CAS-raden, som har øyet.
    await t.reload();
    // Vilkåret på A er beholdt.
    const [a] = await t.rpc("object_props", { ids: [(await t.named("A")).id] });
    assert.equal(a.condition, "k > 2");
  });

  it("endrer flere merkede objekter samtidig", async () => {
    await t.type("A = (1, 1)");
    await t.type("B = (2, 1)");
    // Cmd på macOS og Ctrl ellers merker radene.
    await t.casLine(1).click({ modifiers: ["ControlOrMeta"] });
    await t.casLine(2).click({ modifiers: ["ControlOrMeta"] });
    const box = await properties("B");
    await t.properties("Egenskaper for 2 objekter").waitFor();
    await box.getByRole("tab", { name: "Utseende" }).click();
    await choose(box, "Punktmerke", "Kryss");
    await box.getByRole("button", { name: "Ferdig", exact: true }).click();
    await box.waitFor({ state: "detached" });
    for (const name of ["A", "B"]) assert.equal((await t.drawn(name, "marker")).length, 1, name);
  });

  describe("aksenavn i grafikken", () => {
    const xBox = () => t.page.getByRole("button", { name: /^Navn på x-aksen: / });
    const yBox = () => t.page.getByRole("button", { name: /^Navn på y-aksen: / });
    const labels = async () => {
      const { graphics } = (await t.rpc("view_state")).settings;
      return [graphics.xLabel, graphics.yLabel];
    };

    it("står som bokser med x og y, og navnet kan endres med tastaturet", async () => {
      await t.idle();
      assert.equal(await xBox().innerText(), "x");
      assert.equal(await yBox().innerText(), "y");
      assert.equal(
        await xBox().getAttribute("aria-label"),
        "Navn på x-aksen: x. Trykk Enter for å endre",
      );
      assert.equal(await t.rpc("document_state").then((d) => d.dirty), false);

      // Enter starter redigeringen, og Enter lagrer. Fokus går tilbake til boksen.
      await xBox().focus();
      await t.page.keyboard.press("Enter");
      const field = t.page.getByRole("textbox", { name: "Navn på x-aksen", exact: true });
      await field.waitFor();
      assert.equal(await field.inputValue(), "x");
      await t.page.keyboard.type("tid (s)");
      await t.page.keyboard.press("Enter");
      await t.until(async () => (await labels())[0] === "tid (s)", "navnet lagres i dokumentet");
      assert.equal(await xBox().innerText(), "tid (s)");
      assert.equal(await t.rpc("document_state").then((d) => d.dirty), true);
      assert.ok(
        await xBox().evaluate((el) => el === document.activeElement),
        "fokus tilbake på boksen",
      );

      // Escape avbryter, og et uendret navn lager ikke en endring.
      await t.page.keyboard.press("Enter");
      await field.waitFor();
      await t.page.keyboard.type("støy");
      await t.page.keyboard.press("Escape");
      await field.waitFor({ state: "detached" });
      assert.equal(await xBox().innerText(), "tid (s)");
      assert.deepEqual(await labels(), ["tid (s)", ""]);

      // Tom tekst gir standardnavnet igjen.
      await t.page.keyboard.press("Enter");
      await field.waitFor();
      await field.fill("");
      await t.page.keyboard.press("Enter");
      await t.until(async () => (await labels())[0] === "", "tomt navn");
      assert.equal(await xBox().innerText(), "x");
    });

    it("y-aksen redigeres likedan, og innstillingene viser samme navn", async () => {
      await yBox().click();
      await t.page.getByRole("textbox", { name: "Navn på y-aksen", exact: true }).fill("høyde");
      await t.page.keyboard.press("Enter");
      await t.until(async () => (await labels())[1] === "høyde", "navnet lagres");
      await t.menu("Innstillinger …");
      const box = t.dialog("Innstillinger");
      await box.getByRole("tab", { name: "Grafikk" }).click();
      assert.equal(
        await box.getByRole("textbox", { name: "Navn på y-aksen" }).inputValue(),
        "høyde",
      );
      assert.equal(
        await box.getByRole("textbox", { name: "Navn på x-aksen" }).getAttribute("placeholder"),
        "x",
      );
    });

    it("tar bare imot pekeren med Flytt, så de andre verktøyene klikker gjennom", async () => {
      await t.show("Verktøy");
      await t.idle();
      const over = () =>
        xBox().evaluate((el) => {
          const r = el.getBoundingClientRect();
          return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)?.tagName;
        });
      assert.equal(await over(), "BUTTON");
      await t.tool("Punkt");
      assert.equal(await over(), "CANVAS");
      // Tastaturet når boksen likevel.
      await xBox().focus();
      await t.page.keyboard.press("Enter");
      await t.page.getByRole("textbox", { name: "Navn på x-aksen", exact: true }).waitFor();
      await t.page.keyboard.press("Escape");
      await xBox().waitFor();
      // Escape i boksen avbryter bare redigeringen; verktøyet står.
      assert.equal((await t.objects()).length, 0);
    });
  });

  it("skraverer ulikheter", async () => {
    await t.type("y < 2x + 1");
    await t.type("x^2 + y^2 <= 4");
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
    await t.page.locator(".graphics-texts math").waitFor();

    const box = await properties("k");
    await box.getByRole("checkbox", { name: "Vis glideren i grafikkfeltet" }).check();
    await box.getByRole("button", { name: "Ferdig", exact: true }).click();
    await box.waitFor({ state: "detached" });
    const [widget] = await t.drawn("k", "slider");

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
    await t
      .dialog("Starte eksamensmodus?")
      .getByRole("button", { name: "Start eksamensmodus" })
      .click();
    const banner = t.page.getByRole("region", { name: "Eksamensmodus" });
    await banner.waitFor();
    await t.page.locator(".exam-frame").waitFor({ state: "attached" });
    // Eksamen laster siden på nytt.
    await t.idle();
    assert.equal((await t.objects()).length, 0);
    // Eksamen starter i CAS, også når dokumentet før lå i Graf.
    await t.tabs().getByRole("tab", { name: "2D", exact: true, selected: true }).waitFor();
    await t.show("CAS");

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
    await t.page
      .getByRole("alert")
      .getByText(/mistet fokus/)
      .waitFor();

    // Bare tekst kopiert inne i appen kan limes inn.
    const paste = (text) =>
      t.field().evaluate((field, text) => {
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
    await t.field().evaluate((field) => {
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
    await t
      .dialog("Avslutte eksamensmodus?")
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

  it("viser NOTICE, lisensen og tredjepartslisensene i «Om SkoleCAS» fra Arkiv", async () => {
    const root = new URL("../../", import.meta.url);
    const notice = readFileSync(new URL("NOTICE", root), "utf8");
    const { version } = JSON.parse(readFileSync(new URL("ui/package.json", root), "utf8"));

    await t.menu("Om SkoleCAS");
    const box = t.dialog("Om SkoleCAS");
    await box.waitFor();
    const text = await box.innerText();
    assert.ok(text.includes(`versjon ${version}`), text);
    assert.ok(text.includes("av Lektor Seland"), text);
    // Hver linje i NOTICE står i visningen, og adressen til repoet er en lenke dit.
    for (const line of notice.split("\n").filter((l) => l.trim())) {
      assert.ok(text.includes(line.trim()), `mangler «${line}»`);
    }
    const repo = "https://github.com/atseland/SkoleCAS";
    assert.equal(await box.getByRole("link", { name: repo }).getAttribute("href"), repo);

    // Apache-lisensen og hver tredjepartsdel kan foldes ut og har lisensteksten sin.
    const license = box.locator("details", { hasText: "Apache License 2.0" });
    await license.locator("summary").click();
    assert.match(await license.locator("pre").innerText(), /Apache License\s+Version 2\.0/);
    const parts = await box.locator("details summary").allInnerTexts();
    for (const part of [
      "Ubuntu Light: Ubuntu Font Licence 1.0",
      "Pyodide",
      "Ruff",
      "Atkinson Hyperlegible Mono",
    ]) {
      assert.ok(
        parts.some((p) => p.startsWith(part)),
        `${part} i ${parts}`,
      );
    }
    // Skriftene (3) og Python-delene (6), pluss Apache-lisensen.
    assert.equal(parts.length, 10);

    await t.page.keyboard.press("Escape");
    await t.closed(box);
  });
});
