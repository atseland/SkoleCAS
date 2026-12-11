// Forhåndsvisningen av PDF-en (B9 fase 4, docs/besvarelse.md K9–K11, Q8, U3, U4): sidene slik de
// leveres, toppteksten fra feltene, «(ikke besvart)» og CAS-loggen som vedlegg. Selve utskriften
// til PDF gjør webviewen; den er dekket av ui/e2e-app/pdf.test.mjs.
import assert from "node:assert/strict";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { start } from "./harness.mjs";

let t;

describe("PDF-forhåndsvisningen", () => {
  before(async () => (t = await start()), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.page.getByRole("button", { name: "Arbeid", exact: true }).click();
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const pages = () => t.page.locator(".delivery-preview .d-page");
  const preview = async () => {
    await t.page.getByRole("button", { name: "Forhåndsvis PDF", exact: true }).click();
    await pages().first().waitFor();
    await t.idle();
  };
  const pageTexts = () => pages().evaluateAll((all) => all.map((page) => page.innerText));
  const tab = (name) =>
    t.page
      .getByRole("tablist", { name: "Oppgave", exact: true })
      .getByRole("tab", { name, exact: true });
  const headerField = (name) => t.page.getByRole("textbox", { name, exact: true });

  /** Oppgave 1: a) med svar og en rad som er ute (○), b) uten svar. Oppgave 2: bare a). */
  async function twoTasks() {
    await t.casTypeAll("a)", "2 + 3", "x^2 = 4", "b)", "7 * 6");
    await t.rpc("cas_include", { row: 3, input: "x^2 = 4", included: false });
    await t.rpc("answer_set", { letter: "a", text: "Summen er 5." });
    await t.page.getByRole("button", { name: "Ny oppgave", exact: true }).click();
    await t.until(
      async () => (await tab("Oppgave 2").getAttribute("aria-selected")) === "true",
      "oppgave 2",
    );
    await t.casTypeAll("a)", "1 + 1");
    await t.idle();
  }

  it("viser alle oppgavene fra ny side, svarene, «(ikke besvart)» og bare radene som er med", async () => {
    await twoTasks();
    await preview();
    const texts = await pageTexts();
    assert.equal(texts.length, 2, "hver oppgave på sin side");
    assert.match(texts[0], /Oppgave 1/);
    assert.match(texts[0], /Summen er 5\./);
    assert.match(texts[0], /b\)[\s\S]*\(ikke besvart\)/);
    assert.match(texts[0], /\(5\)/, "rad 5 (7 · 6) er med");
    assert.doesNotMatch(texts[0], /\(3\)/, "rad 3 er ute (○)");
    assert.match(texts[1], /Oppgave 2[\s\S]*\(ikke besvart\)/);
    for (const text of texts) assert.match(text, /side \d/, "toppteksten står på hver side");
    // Arbeidet står urørt under forhåndsvisningen.
    await t.page.getByRole("button", { name: "Arbeid", exact: true }).click();
    await t.casField(3).waitFor();
  });

  it("toppteksten skrives i feltene, står på hver side og lagres i dokumentet", async () => {
    await twoTasks();
    await preview();
    await headerField("Kandidatnummer").fill("1234");
    await headerField("Fag").fill("Matematikk 1T");
    await headerField("Dato").fill("10.12.2026");
    // Sidene viser det med en gang, før motoren har det.
    const metas = () =>
      pages()
        .locator(".d-meta")
        .evaluateAll((all) => all.map((m) => m.innerText.replace(/\s+/g, " ")));
    await t.until(
      async () => (await metas()).every((m) => /Kandidat 1234 · Matematikk 1T/.test(m)),
      "toppteksten",
    );
    await t.until(async () => (await t.rpc("delivery_view")).header.date === "10.12.2026", "sendt");
    assert.deepEqual((await t.rpc("delivery_view")).header, {
      candidate: "1234",
      subject: "Matematikk 1T",
      date: "10.12.2026",
    });
    assert.equal((await t.rpc("document_state")).dirty, true);
    const all = await metas();
    assert.equal(all.length, 2);
    assert.match(all[1], /10\.12\.2026 · side 2/);
  });

  it("en topptekst som ikke er sendt, kommer med før oppgavebytte", async () => {
    await twoTasks();
    await preview();
    await headerField("Fag").fill("R1");
    // Rett til en annen oppgave, før pausen før sending er over.
    await tab("Oppgave 1").click();
    await t.idle();
    assert.equal((await t.rpc("delivery_view")).header.subject, "R1");
  });

  it("CAS-loggen som vedlegg viser hele loggen, også radene som er ute", async () => {
    await twoTasks();
    await preview();
    await t.page.getByRole("checkbox", { name: "Legg ved CAS-loggen" }).check();
    await t.until(async () => (await pageTexts()).length === 3, "vedlegget");
    const appendix = (await pageTexts())[2];
    assert.match(appendix, /Vedlegg: CAS-logg/);
    assert.match(appendix, /\(3\)/, "rad 3 (○) står i loggen");
    assert.equal((await t.rpc("delivery_view")).casLogAttached, true);
  });

  it("mange og brede rader deles på sider og holder seg innenfor sidebredden", async () => {
    const wide = Array.from({ length: 14 }, (_, i) => `x_${i + 1}`).join(" + ");
    // Svært bred: får ikke plass ved siden av figuren (punktet A), og heller ikke alene uten å krympes.
    const widest = Array.from({ length: 90 }, (_, i) => `y_${i + 1}`).join(" + ");
    const rows = ["a)", "A := (1, 2)", `${wide} + ${wide}`, widest];
    for (let i = 1; i <= 40; i++) rows.push(`${i} + ${i}`);
    for (const [i, text] of rows.entries())
      await t.rpc("cas_eval", { row: i + 1, text, mode: "exact" });
    await t.rpc("answer_set", { letter: "a", text: "Ord ".repeat(1500).trim() });
    await preview();
    const layout = await pages().evaluateAll((all) =>
      all.map((page) => {
        const body = page.querySelector(".d-body");
        const box = body.getBoundingClientRect();
        const outside = [...body.querySelectorAll(".d-row, .d-answer, .d-figure")].filter((e) => {
          const r = e.getBoundingClientRect();
          return r.right > box.right + 1 || r.bottom > box.bottom + 1;
        }).length;
        // Klippet inne i raden: innholdet er bredere enn raden.
        const clipped = [...body.querySelectorAll(".d-row")].filter(
          (e) => e.scrollWidth > e.clientWidth + 1,
        ).length;
        return {
          overflow: body.scrollHeight > body.clientHeight + 1,
          outside,
          clipped,
          stacked: body.querySelectorAll(".d-stacked .d-figure[role=img]").length,
          rows: body.querySelectorAll(".d-row").length,
        };
      }),
    );
    assert.ok(layout.length >= 3, `${layout.length} sider`);
    for (const [n, page] of layout.entries()) {
      assert.equal(page.overflow, false, `side ${n + 1} flyter over`);
      assert.equal(page.outside, 0, `side ${n + 1} har noe utenfor`);
      assert.equal(page.clipped, 0, `side ${n + 1} har en rad som er klippet`);
    }
    assert.equal(layout[0].stacked, 1, "figuren står under de brede radene");
    assert.equal(
      layout.reduce((sum, page) => sum + page.rows, 0),
      43,
      "alle radene er med, ingen to ganger",
    );
  });

  it("«Skriv ut …» viser merket som overskrift og beholder nummereringen", async () => {
    await t.casTypeAll("a)", "2 + 3", "b)", "7 * 6");
    await t.idle();
    await t.menu("Skriv ut …");
    const list = t.page.locator(".print-view ol");
    await list.waitFor();
    assert.deepEqual(await list.locator(".print-subtask h3").allInnerTexts(), ["a)", "b)"]);
    assert.equal(await list.locator(":scope > li").count(), 4, "merkene har sitt nummer");
    await t.press(t.page.locator(".print-actions").getByRole("button", { name: "Lukk" }));
    await t.page.locator(".print-view").waitFor({ state: "detached" });
  });

  it("et felt som nettopp er sendt, skrives ikke tilbake før visningen har den nye toppteksten", async () => {
    await t.casTypeAll("a)", "2 + 3");
    await preview();
    // Visningen henger etter: den har ennå den gamle (tomme) toppteksten.
    await t.page.route("**/rpc", async (route) => {
      if (JSON.parse(route.request().postData()).command !== "delivery_view")
        return route.fallback();
      const response = await route.fetch();
      const reply = await response.json();
      reply.ok.header = { candidate: "", subject: "", date: "" };
      await route.fulfill({ response, json: reply });
    });
    try {
      await headerField("Kandidatnummer").fill("1234");
      await t.until(
        async () => (await t.rpc("delivery_view")).header.candidate === "1234",
        "kandidaten sendt",
      );
      await t.idle();
      await headerField("Fag").fill("R1");
      await t.until(
        async () => (await t.rpc("delivery_view")).header.subject === "R1",
        "faget sendt",
      );
      assert.equal((await t.rpc("delivery_view")).header.candidate, "1234", "kandidaten står");
      assert.equal(await headerField("Kandidatnummer").inputValue(), "1234");
    } finally {
      await t.page.unrouteAll({ behavior: "wait" });
    }
  });

  it("feltene i toppteksten tar ikke imot tekst mens dokumentet byttes", async () => {
    // Under et oppgavebytte er hele arbeidsflaten med forhåndsvisningen `inert`; under et bytte av
    // dokument stenges feltene selv, som svarfeltene.
    await preview();
    const field = t.page.locator(".delivery-side input[type=text]").nth(1);
    await t.until(() => field.evaluate((e) => !e.disabled), "visningen er klar");
    let release;
    const held = new Promise((resolve) => (release = resolve));
    await t.page.route("**/rpc", async (route) => {
      if (JSON.parse(route.request().postData()).command !== "new_document")
        return route.fallback();
      await held;
      await route.fallback();
    });
    try {
      // `t.menu` venter på et ledig grensesnitt; her holdes byttet, så menyen klikkes direkte.
      await t.page.getByRole("button", { name: /^(Arkiv|File):/ }).click();
      await t.page.getByRole("menuitem", { name: "Ny", exact: true }).click();
      // `t.until` venter også på et ledig grensesnitt, så feltet polles direkte.
      await field.and(t.page.locator("[readonly]")).waitFor({ timeout: 10_000 });
      release();
      await t.idle();
      const fresh = t.page.locator(".delivery-side input[type=text]").nth(1);
      await t.until(() => fresh.evaluate((e) => !e.readOnly && !e.disabled), "åpent igjen");
    } finally {
      release();
      await t.page.unrouteAll({ behavior: "wait" });
    }
  });

  it("i forhåndsvisningen angrer ikke Ctrl+Z i det skjulte arbeidet, og sifrene velger ikke verktøy", async () => {
    await t.casTypeAll("1 + 1", "2 + 2");
    await t.idle();
    await preview();
    const before = (await t.rpc("cas_rows")).length;
    await t.page.locator(".delivery-scroll").focus();
    await t.page.keyboard.press("Control+z");
    await t.page.keyboard.press("Meta+z");
    await t.page.keyboard.press("2");
    await t.idle();
    assert.equal((await t.rpc("cas_rows")).length, before, "ingenting er angret");
    assert.equal(
      await t.page.locator(".body > .content").getAttribute("inert"),
      "",
      "arbeidet tar ikke imot noe",
    );
    // I «Arbeid» virker angringen som før.
    await t.page.getByRole("button", { name: "Arbeid", exact: true }).click();
    await t.page.locator("body").press("Control+z");
    await t.until(async () => (await t.rpc("cas_rows")).length < before, "angret i arbeidet");
  });

  it("vedlegget viser feilmeldingene og punktene CAS laget, som under raden i CAS", async () => {
    await t.app("2D");
    assert.equal(await t.casConstruct("Sirkel", [0, 0], [2, 0]), 1, "raden fra sirkelverktøyet");
    await t.rpc("cas_eval", { row: 2, text: "1/0", mode: "exact" });
    const [circle, broken] = await t.rpc("cas_rows");
    assert.ok(circle.newPoints, "raden har nye punkter");
    assert.equal(broken.status, "error");
    await preview();
    await t.page.getByRole("checkbox", { name: "Legg ved CAS-loggen" }).check();
    await t.until(
      async () => (await pageTexts()).some((text) => /Vedlegg: CAS-logg/.test(text)),
      "vedlegget",
    );
    const appendix = (await pageTexts()).find((text) => /Vedlegg: CAS-logg/.test(text));
    assert.match(appendix, /Nye punkter:/);
    assert.ok(
      appendix.includes(broken.error.message),
      `feilmeldingen «${broken.error.message}» står i vedlegget`,
    );
    assert.equal(await pages().locator("button").count(), 0, "ingen knapper på sidene");
  });
});
