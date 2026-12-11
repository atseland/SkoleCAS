import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("ytelse: bevegelser i nettleseren", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  /** Bevegelsen er avsluttet av grensesnittet når det ikke er noe igjen å avslutte. */
  const released = async () => !(await t.rpc("end_gesture", {}));

  it("slipper glideren, og ingenting blir stående og vente", async () => {
    await t.type("a = 1");
    await t.type("g = Deriver(a*x^3 + x; x)");
    const sent = [];
    t.page.on("request", (r) => {
      const command = r.postDataJSON?.()?.command;
      if (command === "set_slider" || command === "end_gesture") sent.push(command);
    });
    await t.page.getByRole("slider", { name: "Glider a" }).fill("2");
    await t.until(async () => sent.includes("end_gesture"), "at glideren slippes");
    // Slippet sendes etter den siste verdien, så det ikke åpner en ny bevegelse.
    assert.deepEqual(sent, ["set_slider", "end_gesture"]);
    assert.equal((await t.named("a")).slider.value, 2);
    assert.ok(await released());
    const objects = await t.objects();
    assert.ok(objects.every((o) => !o.pending));
    assert.match((await t.named("g")).text, /Deriver/);
  });

  it("slipper punktet etter en drabevegelse, som blir ett angresteg", async () => {
    await t.type("A = (0, 0)");
    const sent = [];
    t.page.on("request", (r) => {
      const command = r.postDataJSON?.()?.command;
      if (command === "end_gesture") sent.push(command);
    });
    await t.drag([0, 0], [2, 1]);
    await t.until(async () => sent.length === 1, "at punktet slippes");
    assert.ok(await released());
    assert.equal((await t.named("A")).decimalValue, null);
    assert.match((await t.named("A")).text, /\(2, 1\)/);
    await t.rpc("undo");
    assert.match((await t.named("A")).text, /\(0, 0\)/);
  });

  /** Kommandoene siden listen sist ble tømt. */
  const record = () => {
    const sent = [];
    t.page.on("request", (r) => {
      const command = r.postDataJSON?.()?.command;
      if (command) sent.push(command);
    });
    return sent;
  };

  it("henter innholdet og tegnelisten én gang når dokument og oppgave byttes", async () => {
    await t.type("f(x) = x^2");
    await t.type("A = (1, 2)");
    await t.type("Deriver(f)");
    await t.rpc("test_set_dialog_path", { name: "bytte.skcas" });
    assert.deepEqual(await t.rpc("save", { saveAs: true }), { done: true });
    await t.rpc("new_document");
    await t.reload();
    await t.idle();
    const sent = record();
    const count = (command) => sent.filter((c) => c === command).length;
    // Ett kall hver: før gikk flatebyttet og den som lastet, hver sin henting, og grafikken ba om
    // en tegneliste for det gamle innholdet mens utsnittet ble satt. Alle formlene leses i ett kall.
    const once = (what) => {
      assert.equal(count("ui_snapshot"), 1, `${what}: ${sent.join(",")}`);
      assert.equal(count("draw_list"), 1, `${what}: ${sent.join(",")}`);
      assert.ok(count("a11y_speech") <= 1, `${what}: ${sent.join(",")}`);
    };
    await t.page.keyboard.press("Control+o");
    await t.until(() => t.named("A"), "at dokumentet er åpnet");
    await t.idle();
    once("åpne");

    // Oppgave 1 får et eget utsnitt, så det lagrede utsnittet skiller seg fra kameraet som står.
    const box = await t.canvas().boundingBox();
    await t.page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await t.page.mouse.wheel(0, -300);
    await t.idle();
    const tabs = t.page.getByRole("tablist", { name: "Oppgave", exact: true });
    await t.page.getByRole("button", { name: "Ny oppgave", exact: true }).click();
    await t.until(async () => (await tabs.getByRole("tab").count()) === 2, "den nye oppgaven");
    await t.idle();
    const select = async (name, what = name) => {
      sent.length = 0;
      const tab = tabs.getByRole("tab", { name, exact: true });
      await tab.click();
      await t.until(async () => (await tab.getAttribute("aria-selected")) === "true", name);
      await t.idle();
      once(what);
    };
    await select("Oppgave 1");
    await select("Oppgave 2");
    // Fra en oppgave uten grafikk: utsnittet venter på at visningen får en størrelse.
    await t.show("Regneark");
    await t.idle();
    await select("Oppgave 1", "Oppgave 1 fra Regneark");
  });

  it("henter bare det nødvendige for hvert steg i en drabevegelse", async () => {
    await t.type("A = (0, 0)");
    await t.type("B = (3, 1)");
    await t.type("s = Linjestykke(A, B)");
    // En valgt rad har forslag, som ikke skal hentes for hvert steg.
    await t.casField(1).focus();
    await t.idle();
    const sent = record();
    const from = await t.screen(0, 0);
    const to = await t.screen(-2, -2);
    await t.page.mouse.move(...from);
    await t.page.mouse.down();
    await t.idle();
    const steps = 4;
    sent.length = 0;
    for (let i = 1; i <= steps; i++) {
      await t.page.mouse.move(...from.map((v, a) => v + ((to[a] - v) * i) / steps));
      await t.idle();
    }
    assert.deepEqual(
      [...sent].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0)),
      ["draw_list", "move_point", "ui_snapshot"].flatMap((c) => Array(steps).fill(c)),
    );
    sent.length = 0;
    await t.page.mouse.up();
    await t.idle();
    // CAS henter forslag bare når «Flere» er åpen for en funksjon, så de er ikke med her.
    for (const command of ["a11y_view", "a11y_speech"]) {
      assert.ok(sent.includes(command), `${command} etter slippet: ${sent.join(",")}`);
    }
  });

  it("sender ett kall for hvert steg når knotten i grafikkfeltet dras", async () => {
    await t.type("k = 1");
    const { id } = await t.named("k");
    const patch = { sliderShown: true, sliderAt: [-2, 1] };
    await t.rpc("update_object", { ids: [id], patch });
    // Inntastingen henter innholdet på nytt, så glideren vises i feltet.
    await t.type("B = (3, -1)");
    const [left, y] = await t.screen(-2, 1);
    // Sporet er 140 piksler fra -5 til 5.
    const at = (value) => left + ((value + 5) / 10) * 140;
    await t.page.mouse.move(at(1), y);
    await t.idle();
    await t.page.mouse.down();
    await t.idle();
    const sent = record();
    // Det siste stedet er forbi enden: WebKit oppgir pekeren i hele piksler.
    const values = [2, 3, 4, 6];
    for (const value of values) {
      await t.page.mouse.move(at(value), y);
      await t.idle();
    }
    assert.deepEqual(
      [...sent].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0)),
      ["drag_slider", "draw_list", "ui_snapshot"].flatMap((c) => Array(values.length).fill(c)),
    );
    await t.page.mouse.up();
    await t.idle();
    assert.equal((await t.named("k")).slider.value, 5);
  });

  it("viser en endring ved siden av mens en glider animeres, uten å hente forslag", async () => {
    await t.type("a = 1");
    await t.type("A = (a, 0)");
    await t.casField(2).focus();
    await t.idle();
    const sent = record();
    // Grensesnittet blir ikke ledig så lenge animasjonen går, så det ventes på kallene.
    const next = (command) => t.page.waitForRequest((r) => r.postDataJSON?.()?.command === command);
    await t.page.getByRole("button", { name: "Start animasjon av a" }).click();
    for (let frame = 0; frame < 3; frame++) await next("sweep_slider");
    // Knappen velger raden sin, og det spørres om forslag til den én gang.
    sent.length = 0;
    for (let frame = 0; frame < 5; frame++) await next("sweep_slider");
    assert.ok(!sent.includes("suggestions"), `bevegelsen henter ikke forslag: ${sent.join(",")}`);
    // En endring ved siden av animasjonen skal vises mens den går.
    // CAS henter forslag bare med «Flere» åpen, så det ventes på den nye raden i stedet.
    const field = t.field();
    await field.fill("B = (2, 2)");
    await field.press("Enter");
    // `until` venter på at grensesnittet blir ledig, og det blir det ikke under animasjonen.
    await t.page.locator(".cas-row").nth(2).waitFor();
    await t.page.getByRole("button", { name: "Stopp animasjon av a" }).click();
    await t.idle();
    assert.ok(await t.named("B"));
  });
});
