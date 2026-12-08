// Det elever og lærere møter i overgangene: regresjon fra regnearket til grafikken, svar uten
// løsninger, forslag i smale vinduer, panelnavn og forklaringer, og fokus etter utskrift.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { injectAxe, start } from "./harness.mjs";

let t;

describe("Elev- og lærerflyt", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const size = async (width, height) => {
    await t.page.setViewportSize({ width, height });
    await t.idle();
  };
  const violations = async () => {
    await t.idle();
    await injectAxe(t.page);
    return t.page.evaluate(async () => {
      const result = await window.axe.run(document, {
        runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] },
      });
      return result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
    });
  };
  const focused = (locator) => locator.evaluate((e) => e === document.activeElement);

  /** Lim inn to kolonner, merk dem og kopier den lineære modellen til grafikken. */
  const copyRegression = async (rows) => {
    await t.rpc("sheet_paste", { cell: "A1", text: rows.map((r) => r.join("\t")).join("\n") });
    await t.reload();
    await t.show("Regneark");
    const address = t.page.getByRole("textbox", { name: "Celle eller område" });
    await address.fill(`A1:B${rows.length}`);
    await address.press("Enter");
    await t.idle();
    const tools = t.page.getByRole("toolbar", { name: "Regnearkverktøy" });
    await t.press(tools.getByRole("button", { name: "Statistikk og regresjon" }));
    const dialog = t.page.getByRole("dialog");
    await dialog.locator("[data-formula]").waitFor();
    await t.press(dialog.getByRole("button", { name: "Kopier til grafikk" }));
    await t.closed(dialog);
  };
  const toast = () => t.page.locator(".toasts [role=status] .toast");
  /** Alle punktene ligger i utsnittet motoren har fått, og fyller en god del av det. */
  const surrounds = (rows) =>
    t.until(async () => {
      const { graphics: view } = await t.rpc("view_state");
      if (!view) return false;
      const axis = (values, low, high) => {
        const span = Math.max(...values) - Math.min(...values);
        return values.every((v) => v > low && v < high) && span > (high - low) / 5;
      };
      return (
        axis(rows.map((r) => r[0]), view.xmin, view.xmax) &&
        axis(rows.map((r) => r[1]), view.ymin, view.ymax)
      );
    }, "utsnittet rundt dataene");

  it("zoomer til dataene, navngir punktene og kvitterer med angre", async () => {
    await size(900, 600);
    const rows = [[20, 31], [22, 36], [25, 41], [29, 50]];
    await copyRegression(rows);
    await toast().getByText("Punktene (data1) og modellen f er kopiert til grafikken.").waitFor();
    await surrounds(rows);
    assert.deepEqual((await t.objects()).map((o) => o.name), ["data1", "f"]);
    assert.deepEqual(await violations(), []);
    await t.press(toast().getByRole("button", { name: "Angre" }));
    await t.until(async () => (await t.objects()).length === 0, "angringen");
    await t.until(async () => {
      const { graphics: view } = await t.rpc("view_state");
      return view && Math.abs(view.xmin + view.xmax) < 1e-6;
    }, "utsnittet som før");

    // En lang rad som fortsetter utenfor panelet, har et tegn i kanten.
    await copyRegression(rows);
    await t.show("Utforsk");
    const clip = t.page.locator("[data-row]").first().locator(".clip").first();
    await clip.locator(".clip-mark").waitFor();
    assert.equal(await clip.getAttribute("data-more"), "true");
    await clip.locator(".definition").evaluate((e) => (e.scrollLeft = e.scrollWidth));
    await clip.locator(".clip-mark").waitFor({ state: "hidden" });
  });

  it("gir aksene ulik målestokk når dataene krever det, og setter dem tilbake", async () => {
    const rows = [[2000, 120000], [2010, 152000], [2020, 192000]];
    await copyRegression(rows);
    await toast().getByText("Aksene har fått ulik målestokk").waitFor();
    await surrounds(rows);
    assert.equal((await t.rpc("view_state")).settings.graphics.lockRatio, false);
    await t.press(toast().getByRole("button", { name: "Angre" }));
    await t.until(
      async () => (await t.rpc("view_state")).settings.graphics.lockRatio === true,
      "lik målestokk igjen",
    );
  });

  it("forklarer en tom løsningsmengde og en likning som ikke er løst", async () => {
    await t.app("CAS");
    const field = (row) => t.page.getByRole("combobox", { name: `Rad ${row}`, exact: false });
    const enter = async (row, text) => {
      await field(row).fill(text);
      await t.idle();
      await field(row).press("Enter");
      await t.idle();
    };
    await enter(1, "x^2 = 4");
    const rows = t.page.locator(".cas-row");
    await rows.nth(0).locator(".cas-tag", { hasText: "Likning" }).waitFor();
    assert.equal(await rows.nth(0).getByText("Likningen er ikke løst").count(), 0);
    await enter(2, "Løs(x^2 + 1 = 0)");
    await rows.nth(1).locator("output").waitFor();
    assert.equal(await rows.nth(1).getByText("Ingen reelle løsninger").count(), 0);
    await t.page.locator(".cas-keys").getByText("«Løs» løser en likning").waitFor({ state: "attached" });
    assert.deepEqual(await violations(), []);

    await t.app("Graf");
    await t.type("Løs(x^2 = -4)");
    await t.page.locator("[data-row]").getByText("Ingen reelle løsninger.", { exact: false }).waitFor();

    await t.app("Kalkulator");
    const calc = t.page.getByRole("combobox", { name: "Regnestykke" });
    await calc.fill("Løs(x = x + 1)");
    await t.idle();
    await calc.press("Enter");
    await t.page.locator(".calc-note").getByText("Ingen reelle løsninger.").waitFor();
    assert.deepEqual(await violations(), []);
  });

  it("setter de komplekse løsningene i hintet som matematikk, slik svar settes", async () => {
    const lead = "Ingen reelle løsninger. Komplekse løsninger (KLøs):";
    /** Formelen i hintet slik den står på skjermen, og teksten rundt den. */
    const shown = async (note) => {
      await note.locator("math").waitFor();
      return note.evaluate((p) => {
        const rest = p.cloneNode(true);
        rest.querySelectorAll(".math").forEach((m) => m.remove());
        return {
          text: rest.textContent.trim(),
          formula: [...p.querySelector("math").querySelectorAll("mi, mn, mo, mtext")]
            .map((e) => e.textContent)
            .join("")
            .replace(/[\s\u200b]/g, ""),
          said: p.querySelector("[role=math]")?.getAttribute("aria-label"),
        };
      });
    };
    const check = async (note) => {
      const { text, formula, said } = await shown(note);
      assert.equal(text, lead);
      assert.equal(formula, "x=\u22122i\u2228x=2i");
      assert.ok(said && !said.includes("*"), said);
    };

    await t.type("Løs(x^2 = -4)");
    await check(t.page.locator("[data-row] .search-note"));

    await t.app("CAS");
    const field = t.page.getByRole("combobox", { name: "Rad 1", exact: false });
    await field.fill("Løs(x^2 = -4)");
    await t.idle();
    await field.press("Enter");
    await t.idle();
    // CAS-raden har ikke lenger forklaringen under svaret.
    await t.page.locator(".cas-row").first().locator("output").waitFor();
    assert.equal(await t.page.locator(".cas-row").first().locator("p.hint").count(), 0);

    await t.app("Kalkulator");
    const calc = t.page.getByRole("combobox", { name: "Regnestykke" });
    await calc.fill("Løs(x^2 = -4)");
    await t.idle();
    await calc.press("Enter");
    await check(t.page.locator(".calc-note"));
    // Setningen rundt formelen følger språket.
    await t.language("en");
    await t.page.locator(".calc-note").getByText("Complex solutions (CSolve):", { exact: false }).waitFor();
    await t.page.locator(".calc-note math").waitFor();
    assert.deepEqual(await violations(), []);
  });

  it("samler forslagene i Analyser-menyen, som kan brukes med tastaturet", async () => {
    await t.typeAll("g(x) = x", "f(x) = x^2 - 4");
    for (const [width, height] of [[800, 600], [1280, 800]]) {
      await size(width, height);
      const row = t.page.locator("[data-row]").nth(1);
      await row.focus();
      const analyze = row.locator("[data-analyze]");
      await analyze.waitFor();
      const box = await analyze.boundingBox();
      const edge = await row.boundingBox();
      assert.ok(box.x + box.width <= edge.x + edge.width + 0.5, `knappen er hel ved ${width}`);
    }
    await size(900, 600);
    const row = t.page.locator("[data-row]").nth(1);
    await row.focus();
    const more = row.locator("[data-analyze]");
    await more.click();
    const menu = t.page.getByRole("menu", { name: /^Analyser/ });
    await menu.getByRole("menuitem", { name: "Nullpunkter" }).waitFor();
    assert.deepEqual(await violations(), []);
    await t.page.keyboard.press("Escape");
    await menu.waitFor({ state: "detached" });
    assert.equal(await focused(more), true);
    await more.click();
    await t.press(menu.getByRole("menuitem", { name: "Skjæring mellom to grafer" }));
    // g(x) = x og f(x) = x² − 4 krysser hverandre to steder.
    await t.until(async () => (await t.objects()).length === 4, "skjæringspunktene");
  });

  it("kaller verditabellen det samme i tittel og knapp", async () => {
    await t.type("f(x) = x");
    await t.show("Verditabell");
    await t.page.locator(".panelhode h2", { hasText: /^Verditabell$/ }).waitFor();
    assert.deepEqual(await violations(), []);
  });

  it("har egne verktøy under samme navn i Arkiv og «Alle verktøy»", async () => {
    await t.show("Verktøy");
    await t.press(t.page.getByRole("button", { name: "Alle verktøy", exact: true }));
    const all = t.page.getByRole("dialog", { name: "Alle verktøy", exact: true });
    const inPanel = await all.locator(".alle-verktoy-egne button").allInnerTexts();
    await t.press(all.getByRole("button", { name: "Lukk" }));
    await t.press(t.page.getByRole("button", { name: /^(Arkiv|File):/ }));
    const group = t.page.getByRole("menu", { name: "Arkiv" }).getByRole("group", { name: "Egne verktøy" });
    assert.deepEqual(await group.getByRole("menuitem").allInnerTexts(), inPanel);
    await t.page.keyboard.press("Escape");
  });

  it("gir fokus tilbake til Arkiv etter utskrift valgt med musen", async () => {
    await t.type("a = 1");
    const file = t.page.getByRole("button", { name: /^(Arkiv|File):/ });
    await t.menu("Skriv ut …");
    const view = t.dialog("Utskrift");
    await view.waitFor();
    await t.press(view.getByRole("button", { name: "Lukk" }));
    await t.closed(view);
    assert.equal(await focused(file), true);
  });

  it("verktøynavn, CAS-feltet og fokusrammen får plass", async () => {
    await size(1440, 900);
    await t.app("Geometri");
    for (const name of ["Linjestykke", "Mangekant"]) {
      const label = t.page.locator(".verktoykolonne").getByRole("button", { name, exact: true }).locator(".navn");
      const lines = await label.evaluate((span) => {
        const range = document.createRange();
        range.selectNodeContents(span);
        return new Set([...range.getClientRects()].map((r) => Math.round(r.top))).size;
      });
      // Systemskriften på Linux (DejaVu Sans) er bredere enn på macOS og Windows; der deles
      // navnet med bindestrek (se `.verktoykolonne .stripeknapp` i geometri.css), som er den tiltenkte reserveløsningen.
      assert.equal(lines, process.platform === "linux" ? Math.min(lines, 2) : 1, `${name} står på én linje`);
    }

    await size(800, 600);
    await t.app("CAS");
    const cas = await t.page.locator(".workspace > .panel-cas").boundingBox();
    assert.ok(cas.width >= 300, `CAS er hovedfeltet i CAS (${cas.width} px)`);

    await t.app("Graf");
    await t.type("f(x) = x^2");
    const row = t.page.locator(".row").first();
    await row.focus();
    await t.page.keyboard.press("Shift");
    assert.equal(await row.evaluate((e) => getComputedStyle(e).outlineOffset), "-3px");
  });
});
