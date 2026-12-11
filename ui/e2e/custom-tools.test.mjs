// Egendefinerte verktøy og animasjonseksport, mot den ekte motoren. Filvelgeren er byttet ut med
// testkommandoen `test_set_dialog_path`, så alt skrives i testens arbeidsmappe.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { BROWSER, CLICK_ERROR, injectAxe, start, VIEWPORT } from "./harness.mjs";

const CUSTOM_TOOLS_SKIP =
  "Egne verktøy er bevisst koblet ut (brukerens beslutning 2026-12-08); se CUSTOM_TOOLS_ENABLED i ui/src/flags.ts";

let t;

/** Bildene i en GIF, talt ved å gå gjennom blokkene. */
function gifFrames(bytes) {
  const table = (packed) => (packed & 0x80 ? 3 * (2 << (packed & 7)) : 0);
  let at = 13 + table(bytes[10]);
  const skipBlocks = () => {
    while (bytes[at] !== 0) at += bytes[at] + 1;
    at += 1;
  };
  let frames = 0;
  while (at < bytes.length) {
    const block = bytes[at++];
    if (block === 0x3b) return frames;
    if (block === 0x21) {
      at += 1;
      skipBlocks();
    } else if (block === 0x2c) {
      at += 9 + table(bytes[at + 8]) + 1;
      skipBlocks();
      frames += 1;
    } else throw new Error(`ukjent blokk ${block} ved ${at - 1}`);
  }
  throw new Error("GIF-filen mangler avslutningen");
}

/** Antall filer i en zip, fra slutten av katalogen. */
function zipEntries(bytes) {
  const end = bytes.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
  return bytes.readUInt16LE(end + 10);
}

describe("Egendefinerte verktøy og animasjonseksport", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  async function accessible(what) {
    await t.idle();
    const { page } = t;
    await injectAxe(page);
    const found = await page.evaluate(async () => {
      const result = await window.axe.run(document.querySelector("dialog"), {
        runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] },
      });
      return result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" "))}`);
    });
    assert.deepEqual(found, [], `axe i ${what}`);
  }

  /** `x` i den loddrette linjen objektet tegnes som. */
  async function verticalAt(name) {
    const { id } = await t.named(name);
    const { items } = await t.rpc("draw_list", { view: "graphics", viewport: VIEWPORT });
    const line = items.find((i) => i.object === id && i.type === "polyline");
    assert.ok(line, `${name} tegnes`);
    const xs = line.points.map((p) => p[0]);
    // Et dratt punkt rundes til utsnittets oppløsning, et klikket ikke: med hele piksler står
    // linjen derfor ørlite skjevt.
    const tilt = BROWSER === "webkit" ? CLICK_ERROR : 1e-9;
    assert.ok(Math.max(...xs) - Math.min(...xs) < tilt, `${name} er loddrett: ${xs}`);
    return xs[0];
  }
  /** Linjen står i `x`, så nøyaktig som klikkene den bygger på. */
  const standsAt = (name, x) =>
    t.until(
      async () => Math.abs((await verticalAt(name)) - x) < CLICK_ERROR,
      `${name} ved x = ${x}`,
    );

  const lines = async () => (await t.objects()).filter((o) => o.kind === "line");

  /** Lag verktøyet «MinNormal» av en midtnormal gjennom dialogen. */
  async function createTool({ audit = false } = {}) {
    await t.type("A = (0, 0)");
    await t.type("B = (2, 0)");
    await t.type("g = Midtnormal(A, B)");
    await t.menu("Lag nytt verktøy …");
    const box = t.dialog("Lag nytt verktøy");
    await box.getByRole("checkbox", { name: /^g/ }).check();
    await box.getByRole("button", { name: "Neste", exact: true }).click();
    // Forslaget er de frie punktene, i den rekkefølgen de ble laget.
    await box.getByRole("checkbox", { name: "Inndata: A (punkt)", checked: true }).waitFor();
    await box.getByRole("checkbox", { name: "Inndata: B (punkt)", checked: true }).waitFor();
    const order = box.getByRole("list", { name: "Rekkefølgen på inndata" });
    assert.match(await order.innerText(), /A punkt[\s\S]*B punkt/);
    await box.getByRole("button", { name: "Neste", exact: true }).click();
    await box.getByRole("textbox", { name: "Navn (også kommandoen)" }).fill("MinNormal");
    await box.getByRole("textbox", { name: "Hjelpetekst" }).fill("Midtnormalen til to punkter");
    await box.getByRole("radio", { name: "Midtnormal" }).focus();
    await t.page.keyboard.press("Space");
    if (audit) await accessible("Lag nytt verktøy");
    await box.getByRole("button", { name: "Lag verktøy", exact: true }).click();
    await t.closed(box);
  }

  it("lager et verktøy, bruker det på nye punkter og som kommando", {
    skip: CUSTOM_TOOLS_SKIP,
  }, async () => {
    await createTool({ audit: true });
    await t.show("Verktøy");
    await t.tool("MinNormal");
    const before = (await t.objects()).length;
    await t.click(-3, -2);
    await t.click(-1, -2);
    await t.until(async () => (await t.objects()).length === before + 3, "to punkter og en linje");
    const made = (await lines()).at(-1);
    await standsAt(made.name, -2);
    // Utdataene følger inndataene når de flyttes.
    await t.tool("Flytt");
    await t.drag([-1, -2], [3, -2]);
    await standsAt(made.name, 0);

    // Som kommando, med autoforslag og parameterhint.
    await t.show("CAS");
    await t.type("C = (-4, 1)");
    await t.type("D = (-2, 1)");
    const field = t.field();
    await field.fill("");
    await field.pressSequentially("MinNo");
    await t.page.getByRole("option", { name: /MinNormal\(A, B\)/ }).waitFor();
    await t.type("h = MinNormal(C, D)");
    await standsAt("h", -3);
    const wrong = await t.rpc("eval_input", { text: "MinNormal(C)" });
    assert.equal(wrong.status, "error");

    // Ett angresteg for hele bruken.
    const count = (await t.objects()).length;
    await t.rpc("undo");
    assert.equal((await t.objects()).length, count - 1);
  });

  it("beholder verktøyet gjennom lagring, eksport, sletting og import", {
    skip: CUSTOM_TOOLS_SKIP,
  }, async () => {
    await createTool();
    await t.rpc("test_set_dialog_path", { name: "verktoy.skcas" });
    await t.rpc("save", { saveAs: true });
    await t.rpc("new_document");
    assert.equal((await t.rpc("customtool_list")).document.length, 0);
    await t.rpc("open", {});
    await t.reload();
    await t.field().waitFor();
    assert.equal((await t.rpc("customtool_list")).document[0].signature, "MinNormal(A, B)");
    await t.type("C = (2, 2)");
    await t.type("k = MinNormal(A, C)");
    assert.equal((await t.named("k")).error, null);

    await t.menu("Administrer verktøy …");
    const box = t.dialog("Administrer verktøy");
    await box.getByText("MinNormal(A, B)").waitFor();
    await accessible("Administrer verktøy");
    await t.rpc("test_set_dialog_path", { name: "min.skverktøy" });
    await box.getByRole("button", { name: "Eksporter verktøyet MinNormal" }).click();
    const file = join(t.work, "min.skverktøy");
    await t.until(() => existsSync(file), "verktøyfilen");
    assert.equal(readFileSync(file).subarray(0, 2).toString(), "PK");
    await box.getByRole("button", { name: "Slett verktøyet MinNormal" }).click();
    await t.until(
      async () => (await t.rpc("customtool_list")).document.length === 0,
      "at verktøyet er slettet",
    );
    // Objektene verktøyet laget, blir stående.
    assert.ok(await t.named("k"));
    await box.getByRole("button", { name: "Importer til biblioteket …" }).click();
    await box.getByText("Importerte 1 verktøy. Hoppet over 0.").waitFor();
    await box.getByRole("button", { name: "Rediger verktøyet MinNormal" }).click();
    await box.getByRole("textbox", { name: "Navn (også kommandoen)" }).fill("Speilakse");
    await box.getByRole("button", { name: "Lagre endringene" }).click();
    await box.getByText("Speilakse(A, B)").waitFor();
    await box.getByRole("button", { name: "Lukk", exact: true }).click();
    await t.closed(box);
    // Biblioteket følger med til nye dokumenter og overlever omstart.
    await t.rpc("test_restart");
    assert.equal((await t.rpc("customtool_list")).library[0].name, "Speilakse");
  });

  it("gir verktøyet objekter fra objektlisten med tastaturet", {
    skip: CUSTOM_TOOLS_SKIP,
  }, async () => {
    await createTool();
    await t.type("C = (4, 2)");
    await t.show("Verktøy");
    await t.tool("MinNormal");
    await t.canvas().focus();
    await t.page.keyboard.press("Enter");
    await t.page.locator(".a11y-navigator.open [data-a11y-object]").first().waitFor();
    const before = (await lines()).length;
    const pick = async (pattern) => {
      const item = t.page
        .locator(".a11y-navigator [data-a11y-object]")
        .filter({ hasText: pattern });
      await item.first().focus();
      await t.page.keyboard.press("Enter");
    };
    await pick(/^Punkt A/);
    await t.until(
      async () => /Venter på mer/.test(await t.page.locator("[data-announcer]").textContent()),
      "at første punkt er valgt",
    );
    await pick(/^Punkt C/);
    await t.until(async () => (await lines()).length === before + 1, "linjen");
  });

  /** Åpne eksportdialogen og fyll ut antall bilder. */
  async function animation(frames) {
    await t.type("a = 1");
    await t.type("f(x) = a x^2 - 2");
    await t.menu("Eksporter animasjon …");
    const box = t.dialog("Eksporter animasjon");
    await box.getByRole("combobox", { name: "Animer" }).waitFor();
    await box.getByRole("spinbutton", { name: "Antall bilder" }).fill(String(frames));
    return box;
  }

  it("eksporterer en glider som GIF og som PNG-bilder", async () => {
    const box = await animation(8);
    await accessible("Eksporter animasjon");
    await t.rpc("test_set_dialog_path", { name: "anim.gif" });
    const revision = await t.rpc("document_state");
    await box.getByRole("button", { name: "Lag animasjon" }).click();
    await box.getByText("Lagret.").waitFor({ timeout: 120_000 });
    const gif = readFileSync(join(t.work, "anim.gif"));
    assert.equal(gif.subarray(0, 6).toString(), "GIF89a");
    assert.equal(gif.readUInt16LE(6), 480);
    assert.equal(gif.readUInt16LE(8), 320);
    assert.equal(gifFrames(gif), 8);
    assert.deepEqual(await t.rpc("document_state"), revision, "dokumentet er urørt");

    await box.getByRole("combobox", { name: "Format" }).selectOption({ label: "PNG-bilder i zip" });
    await t.rpc("test_set_dialog_path", { name: "bilder.zip" });
    await box.getByRole("button", { name: "Lag animasjon" }).click();
    const zip = join(t.work, "bilder.zip");
    await t.until(() => existsSync(zip), "zip-filen");
    await box.getByText("Lagret.").waitFor({ timeout: 120_000 });
    assert.equal(zipEntries(readFileSync(zip)), 8);
  });

  it("fyller inn området til objektet som er valgt når dialogen åpnes", async () => {
    const box = await animation(8);
    const [first] = await t.rpc("anim_objects", { viewport: VIEWPORT });
    assert.ok(
      first.from !== 0 || first.to !== 1,
      "området skiller seg fra feltenes startverdier 0 og 1",
    );
    const value = async (name) =>
      Number(await box.getByRole("textbox", { name, exact: true }).inputValue());
    await t.until(
      async () => (await value("Fra")) === first.from && (await value("Til")) === first.to,
      "området",
    );
  });

  // Solid 2-grunnlaget (Codex-review av fase 1): også når eleven bytter objekt, er det området til det
  // nye objektet som fylles inn og sendes.
  it("fyller inn og sender området til objektet eleven bytter til", async () => {
    await t.type("b = 40");
    const box = await animation(8);
    const objects = await t.rpc("anim_objects", { viewport: VIEWPORT });
    const shownFirst = Number(await box.getByRole("combobox", { name: "Animer" }).inputValue());
    const first = objects.find((o) => o.id === shownFirst);
    const other = objects.find(
      (o) => o.id !== shownFirst && (o.from !== first.from || o.to !== first.to),
    );
    assert.ok(other, `et objekt med et annet område enn det første: ${JSON.stringify(objects)}`);
    await box.getByRole("combobox", { name: "Animer" }).selectOption(String(other.id));
    const value = async (name) =>
      Number(await box.getByRole("textbox", { name, exact: true }).inputValue());
    await t.until(
      async () => (await value("Fra")) === other.from && (await value("Til")) === other.to,
      "området",
    );
    const sent = [];
    const listen = (r) => {
      const body = r.postDataJSON?.();
      if (body?.command === "anim_start") sent.push(body.args.request);
    };
    t.page.on("request", listen);
    await t.rpc("test_set_dialog_path", { name: "bytte.gif" });
    await box.getByRole("button", { name: "Lag animasjon" }).click();
    await box.getByText("Lagret.").waitFor({ timeout: 120_000 });
    t.page.off("request", listen);
    assert.deepEqual(
      sent.map(({ object, from, to }) => ({ object, from, to })),
      [{ object: other.id, from: other.from, to: other.to }],
    );
  });

  it("kan avbryte en lang eksport", async () => {
    const box = await animation(600);
    await t.rpc("test_set_dialog_path", { name: "lang.gif" });
    await box.getByRole("button", { name: "Lag animasjon" }).click();
    await box.getByRole("progressbar").waitFor();
    await box.getByRole("button", { name: "Avbryt eksporten" }).click();
    await box.getByRole("progressbar").waitFor({ state: "detached" });
    await box.getByRole("button", { name: "Lag animasjon", disabled: false }).waitFor();
    // Avbruddet står i kø bak steget som tegnes; grensesnittet viser det før motoren har fått det.
    await t.idle();
    await assert.rejects(t.rpc("anim_step"), /ingen eksport/);
    assert.ok(!existsSync(join(t.work, "lang.gif")));
  });

  it("viser ingen framdrift når eksporten avbrytes mens den starter", async () => {
    const box = await animation(600);
    // Starten holdes igjen til det er avbrutt.
    let release;
    const cancelled = new Promise((done) => (release = done));
    await t.page.route("**/rpc", async (route) => {
      if (route.request().postDataJSON().command === "anim_start") await cancelled;
      await route.continue();
    });
    await box.getByRole("button", { name: "Lag animasjon" }).click();
    await box.getByRole("button", { name: "Avbryt eksporten" }).click();
    release();
    await t.idle();
    assert.equal(await box.getByRole("progressbar").count(), 0);
    assert.ok(await box.getByRole("button", { name: "Lag animasjon" }).isEnabled());
    await assert.rejects(t.rpc("anim_step"), /ingen eksport/);
  });
});
