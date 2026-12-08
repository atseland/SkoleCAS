// Universell utforming: axe-core (WCAG 2.1 A og AA) på alle visninger og dialoger i begge temaer.
//
// `A11Y_RECORD=fil.json` skriver bare ned funnene uten å feile; brukes til å måle før og etter.
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { BROWSER, GL, injectAxe, start } from "./harness.mjs";
import { EXAM_SKIP } from "./exam-off.mjs";

const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"];
const RECORD = process.env.A11Y_RECORD;
/** Regler utenfor WCAG-merkene som dekker struktur: landemerker, overskrifter og like id-er. */
const STRUCTURE = [
  "heading-order",
  "page-has-heading-one",
  "landmark-one-main",
  "landmark-unique",
  "landmark-no-duplicate-banner",
  "landmark-banner-is-top-level",
  "landmark-main-is-top-level",
  "region",
  "duplicate-id",
  "duplicate-id-aria",
  "aria-allowed-role",
  "aria-dialog-name",
  "empty-heading",
  "tabindex",
];

let t;
const recorded = {};

async function audit() {
  await t.idle();
  const page = t.page;
  // Overganger skal være ferdige før fargene måles. Animasjoner uten ende ventes ikke ut.
  await page.evaluate(() =>
    Promise.all(
      document
        .getAnimations()
        .filter((a) => a.effect?.getComputedTiming().endTime !== Infinity)
        .map((a) => a.finished.catch(() => undefined)),
    ),
  );
  await injectAxe(page);
  return page.evaluate(
    async ([values, rules]) => {
      const result = await window.axe.run(document, { runOnly: { type: "tag", values } });
      const structure = await window.axe.run(document, { runOnly: { type: "rule", values: rules } });
      const brief = (list) =>
        list.map((v) => ({
          id: v.id,
          impact: v.impact,
          nodes: v.nodes.map((n) => ({
            target: n.target.join(" "),
            summary: n.failureSummary?.split("\n").slice(0, 3).join(" "),
          })),
        }));
      return {
        violations: brief(result.violations),
        structure: brief(structure.violations),
        incomplete: brief(result.incomplete),
      };
    },
    [TAGS, STRUCTURE],
  );
}

async function check(name) {
  const result = await audit();
  const count = (list) => list.reduce((sum, v) => sum + v.nodes.length, 0);
  const nodes = count(result.violations);
  recorded[name] = { rules: result.violations.length, nodes, extra: count(result.structure), ...result };
  if (RECORD) return;
  assert.deepEqual(
    [...result.violations, ...result.structure].map((v) => `${v.id}: ${v.nodes.map((n) => `${n.target} (${n.summary})`).join("; ")}`),
    [],
    name,
  );
}

// Tilstander.

const SEED = [
  "f(x) = x^2 - 3",
  "a = 2",
  "g(x) = a x + 1",
  "A = (1, 2)",
  "B = (3, 1)",
  "s = Linjestykke(A, B)",
  "c = Sirkel(A, B)",
  "p = Mangekant((0,0), (2,0), (1,1.5))",
  "x^2 + y^2 = 9",
  "L = {1, 2, 3}",
];

async function seed(lines = SEED) {
  for (const text of lines) await t.rpc("eval_input", { text });
  await reload();
}

async function reload() {
  await t.reload();
  await t.page.getByRole("combobox", { name: "Inntasting" }).waitFor();
}

/** En tast sendes først når grensesnittet er ledig; ellers kan den treffe det forrige bildet. */
const submit = async (field, key = "Enter") => {
  await t.idle();
  await field.press(key);
};
const panel = (name) => t.show(name);

/** Gå gjennom fanene i en åpen dialog og undersøk hver av dem. */
async function tabs(box, name) {
  await box.waitFor();
  const all = box.getByRole("tab");
  const count = await all.count();
  for (let i = 0; i < count; i++) {
    await all.nth(i).click();
    await check(`${name}, fane ${i + 1}`);
  }
  if (count === 0) await check(name);
}

const SCENARIOS = {
  Graf: async (name) => {
    await seed();
    await t.page.locator("[data-row]").nth(2).focus();
    await check(name);
    const field = t.page.getByRole("combobox", { name: "Inntasting" });
    await field.fill("h(x) = Q(x)");
    await submit(field);
    await t.page.getByRole("alert").first().waitFor();
    await check(`${name}, feilmelding`);
  },
  Geometri: async (name) => {
    await seed();
    await t.app("Geometri");
    await t.tool("Linjestykke");
    await check(name);
  },
  "3D": async (name) => {
    await seed(["P = (1, 2, 3)", "Q = (-1, 0, 1)", "z = x^2/4 + y^2/4"]);
    await t.app("3D");
    await t.page.locator(".space[data-quality]").waitFor();
    await check(name);
  },
  CAS: async (name) => {
    await t.rpc("cas_eval", { row: 1, text: "x^2 - 4 = 0", mode: "solve" });
    await t.rpc("cas_eval", { row: 2, text: "1/3 + 1/4", mode: "exact" });
    await t.rpc("cas_eval", { row: 3, text: "f(x) := x^2", mode: "exact" });
    await reload();
    await t.app("CAS");
    await t.page.locator(".cas-row output").first().waitFor();
    await check(name);
  },
  Sannsynlighet: async (name) => {
    await t.app("Sannsynlighet");
    const region = t.page.getByRole("region", { name: "Sannsynlighet", exact: true });
    await region.locator(".probability-value output").waitFor();
    await check(name);
    await region.getByRole("button", { name: "Tabell", exact: true }).click();
    await region.locator("tbody tr").first().waitFor();
    await check(`${name}, tabell`);
    await region.getByRole("button", { name: "Hypotesetest", exact: true }).click();
    await check(`${name}, tester`);
  },
  Kalkulator: async (name) => {
    await t.app("Kalkulator");
    const field = t.page.getByRole("combobox", { name: "Regnestykke" });
    await field.fill("sqrt(8) + 1/3");
    await submit(field);
    await t.page.locator("output[data-exact]").first().waitFor();
    await check(name);
    await t.page.getByRole("switch", { name: "Talltaster" }).click();
    await check(`${name}, talltaster`);
    await t.page.getByRole("button", { name: "Matematisk tastatur" }).click();
    await check(`${name}, matematisk tastatur`);
  },
  Regneark: async (name) => {
    await t.rpc("sheet_paste", { cell: "A1", text: "x\ty\n1\t2\n2\t4\n3\t7\n=A2+\t=1/0" });
    await reload();
    await panel("Regneark");
    await t.page.locator('[data-cell="A2"]').click();
    await check(name);
    await t.page.locator('[data-cell="A2"]').click({ button: "right" });
    await t.page.getByRole("menu").waitFor();
    await check(`${name}, meny`);
    await t.page.keyboard.press("Escape");
    const address = t.page.getByRole("textbox", { name: "Celle eller område" });
    await address.fill("A2:B4");
    await address.press("Enter");
    await t.page.getByRole("button", { name: "Statistikk og regresjon …", exact: true }).click();
    const stats = t.page.getByRole("dialog");
    // To tallkolonner åpner med regresjon.
    await stats.locator("[data-formula]").waitFor();
    await check(`${name}, regresjonsdialog`);
    await stats.getByRole("button", { name: "Én variabel", exact: true }).click();
    await stats.locator("[data-stat]").first().waitFor();
    await check(`${name}, statistikkdialog`);
    await stats.getByRole("combobox", { name: "Data" }).selectOption("A2:B4");
    await stats.getByText("slår sammen kolonnene").waitFor();
    await check(`${name}, hele merkingen`);
  },
  Verditabell: async (name) => {
    await seed(["f(x) = x^2 - 3", "g(x) = 2x"]);
    await panel("Verditabell");
    await t.page.locator("table.value-table").first().waitFor();
    await check(name);
  },
  Verktøypanel: async (name) => {
    await t.app("Geometri");
    await check(name);
  },
  "Meny, forslag og fullføring": async (name) => {
    await seed(["f(x) = x^2"]);
    await t.page.getByRole("button", { name: /^Arkiv:/ }).click();
    await t.page.getByRole("menu").waitFor();
    await check(`${name}: arkivmeny`);
    await t.page.keyboard.press("Escape");
    await t.page.getByRole("button", { name: /^Meny for/ }).first().click();
    await check(`${name}: radmeny`);
    await t.page.keyboard.press("Escape");
    const field = t.page.getByRole("combobox", { name: "Inntasting" });
    await field.pressSequentially("Sk");
    await t.page.getByRole("listbox").waitFor();
    await check(`${name}: fullføring`);
    await field.fill("");
    await field.pressSequentially("Sirkel(");
    await t.page.locator("[data-active-param]").waitFor();
    await check(`${name}: parameterhjelp`);
  },
  "Dialog innstillinger": async (name) => {
    await t.menu("Innstillinger …");
    await tabs(t.dialog("Innstillinger"), name);
  },
  "Dialog egenskaper": async (name) => {
    await seed(["a = 2", "A = (1, 2)"]);
    const { text } = await t.named("a");
    await t.page.getByRole("button", { name: `Meny for ${text}` }).click();
    await t.page.getByRole("menuitem", { name: "Egenskaper …" }).click();
    await tabs(t.properties(), name);
  },
  "Dialog hjelp": async (name) => {
    await t.menu("Hjelp og hurtigtaster", { exact: false });
    const box = t.dialog("Kommandohjelp");
    await box.waitFor();
    await check(name);
  },
  "Dialog eksport": async (name) => {
    await seed(["f(x) = x^2"]);
    await t.menu("Eksporter …");
    await tabs(t.page.getByRole("dialog"), name);
    await t.page.keyboard.press("Escape");
    await t.menu("Skriv ut …");
    await t.page.getByRole("dialog").waitFor();
    await check(`${name}: utskrift`);
  },
  "Dialog eksamen": async (name) => {
    await t.menu("Start eksamensmodus …");
    const ask = t.dialog("Starte eksamensmodus?");
    await ask.waitFor();
    await check(`${name}: start`);
    await ask.getByRole("button", { name: "Start eksamensmodus" }).click();
    const banner = t.page.getByRole("region", { name: "Eksamensmodus" });
    await banner.waitFor();
    // Eksamen laster siden på nytt.
    await t.idle();
    await t.page.evaluate(() => window.dispatchEvent(new Event("blur")));
    await t.page.evaluate(() => window.dispatchEvent(new Event("focus")));
    await t.page.locator(".exam-warning").waitFor();
    await check(`${name}: banner og varsel`);
    await banner.getByRole("button", { name: "Avslutt eksamensmodus" }).click();
    const end = t.dialog("Avslutte eksamensmodus?");
    await end.waitFor();
    await check(`${name}: slutt`);
    await end.getByRole("button", { name: "Avslutt eksamensmodus" }).click();
    await t.dialog("Eksamensmodus er avsluttet").waitFor();
    await check(`${name}: oppsummering`);
  },
  "Dialog lukking": async (name) => {
    await t.type("a = 1");
    await t.page.evaluate(() => window.dispatchEvent(new CustomEvent("skolecas:close-requested")));
    await t.page.getByRole("dialog").waitFor();
    await check(name);
  },
  "Dialog gjenoppretting": async (name) => {
    await t.type("a = 1");
    await t.rpc("autosave");
    await t.rpc("test_restart");
    await t.reload();
    await t.dialog("Gjenopprette arbeid?").waitFor();
    await check(name);
  },
  "Dialog substituer": async (name) => {
    await t.app("CAS");
    await t.page.getByRole("combobox", { name: /^CAS-inntasting for rad/ }).last().fill("x^2 + 1");
    await t.page.getByRole("group", { name: /^Neste steg/ }).getByRole("button", { name: "Flere", exact: true }).click();
    await t.page.getByRole("menu", { name: "Flere" }).getByRole("menuitem", { name: "Substituer", exact: true }).click();
    await t.dialog("Substituer").waitFor();
    await check(name);
  },
  // Beskjed med «Angre», merknadene om CAS og tomme grafer, og feil ved feltet.
  "Beskjeder og merknader": async (name) => {
    await t.rpc("cas_eval", { row: 1, text: "p(x) := x^2", mode: "exact" });
    // En funksjon fra CAS tegnes med en gang; skjult står den bare i CAS, og merknaden vises.
    await t.rpc("cas_show", { row: 1, shown: false });
    await seed(["A = (0, 0)", "B = (2, 0)", "s = Linjestykke(A, B)", "h(x) = 1/0"]);
    await t.page.getByRole("button", { name: /^Meny for A =/ }).click();
    await t.page.getByRole("menuitem", { name: /^Slett [A-Za-z]$/ }).click();
    await t.page.locator(".toasts").getByRole("button", { name: "Angre" }).waitFor();
    await t.page.locator(".cas-only").waitFor();
    await check(`${name}: algebra`);
    await t.app("CAS");
    await t.page.locator(".cas-tag", { hasText: "Definisjon" }).waitFor();
    await check(`${name}: CAS`);
    await t.app("Sannsynlighet");
    const region = t.page.getByRole("region", { name: "Sannsynlighet", exact: true });
    await region.locator(".probability-value output").waitFor();
    const parameter = region.getByRole("textbox", { name: "p", exact: true });
    await t.idle();
    await parameter.fill("2");
    await submit(parameter);
    await region.locator(".probability-display.stale").waitFor();
    await check(`${name}: ugyldig parameter`);
    await region.getByRole("button", { name: "Tabell", exact: true }).click();
    await check(`${name}: ugyldig parameter, tabell`);
  },
  "Dialog verktøyverdi": async (name) => {
    await t.app("Geometri");
    await t.tool("Sirkel med radius");
    await t.click(1, 1);
    await t.page.getByRole("dialog").waitFor();
    await check(name);
  },
};

describe("Universell utforming", () => {
  before(async () => (t = await start({ args: GL })), { timeout: 600_000 });
  after(async () => {
    if (RECORD) writeFileSync(RECORD, JSON.stringify(recorded, null, 1));
    await t?.stop();
  });
  // Hver test får en ny side med utgangsstørrelsen; medievalgene under følger med.
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  for (const theme of ["light", "dark"]) {
    describe(`axe, ${theme}`, () => {
      before(() => t.emulateMedia({ colorScheme: theme, reducedMotion: null, contrast: null }));
      for (const [name, scenario] of Object.entries(SCENARIOS)) {
        it(name, { skip: name === "Dialog eksamen" && EXAM_SKIP }, () =>
          scenario(`${theme}: ${name}`),
        );
      }
    });
  }

  describe("tastatur, skjermleser og visning", () => {
    before(() => t.emulateMedia({ colorScheme: "light", reducedMotion: null, contrast: null }));
    keyboardTests();
    visualTests();
  });
});

// Tastatur og skjermleser.

const press = async (key) => {
  await t.idle();
  await t.page.keyboard.press(key);
};
/** WebKit på macOS tar bare tekstfelt med Tab; Alt (Option) går innom lenker og knapper også. */
const TAB = BROWSER === "webkit" ? "Alt+Tab" : "Tab";
/** Tab flytter bare fokus; i lange rekker ventes det ikke mellom hvert trykk. */
const tab = () => t.page.keyboard.press(TAB);
/** Det fokuserte elementets navn slik testene trenger det. */
const focused = () =>
  t.page.evaluate(() => {
    const e = document.activeElement;
    return e?.getAttribute("aria-valuetext") ?? e?.getAttribute("aria-label") ?? e?.textContent?.trim();
  });
const focusIs = (pattern, what) => t.until(async () => pattern.test((await focused()) ?? ""), what);
const position = async (name) => (await t.named(name)).text;
const announced = (pattern) =>
  t.until(
    async () => pattern.test(await t.page.locator("[data-announcer]").textContent()),
    `kunngjøringen ${pattern}`,
  );

async function openList() {
  await t.canvas().focus();
  await press("Enter");
  await t.page.locator(".a11y-navigator.open [data-a11y-object]").first().waitFor();
  await t.until(
    () => t.page.evaluate(() => document.activeElement?.hasAttribute("data-a11y-object")),
    "fokus i objektlisten",
  );
}

function keyboardTests() {
  it("har en hopplenke til inntastingen som første stopp", async () => {
    // En side som nettopp er åpnet: harnessen har klikket på Graf, og Tab ville fortsatt derfra.
    await t.reload();
    await press(TAB);
    await focusIs(/^Hopp til inntastingen$/, "hopplenken");
    assert.ok((await t.page.locator(".skip-link").boundingBox()).y >= 0, "synlig med fokus");
    await press("Enter");
    await focusIs(/^Inntasting$/, "inntastingsfeltet");
  });

  it("flytter et punkt med tastaturet fra objektlisten, med rutesteg og finsteg", async () => {
    await seed(["A = (1, 2)"]);
    await openList();
    await focusIs(/^Punkt A i \(1, 2\)$/, "punktet i listen");
    await press("Enter");
    await announced(/A er valgt og kan flyttes/);
    await press("ArrowRight");
    await t.until(async () => (await position("A")) === "A = (3, 2)", "ett rutesteg");
    await press("Shift+ArrowUp");
    await t.until(async () => (await position("A")) === "A = (3, 2.2)", "finsteget");
    await focusIs(/^Punkt A i \(3, 2\.2\)$/, "ny beskrivelse");
    await announced(/Punkt A i \(3, 2\.2\)/);
    // Egenskapene nås uten høyreklikk, og fokus kommer tilbake til listen.
    await press("Shift+F10");
    await t.properties().waitFor();
    await press("Escape");
    await t.properties().waitFor({ state: "detached" });
    await focusIs(/^Punkt A/, "fokus tilbake i listen");
    // Escape slipper punktet, neste lukker listen og går tilbake til knappen.
    await press("Escape");
    await press("Escape");
    await t.page.locator(".a11y-navigator:not(.open)").waitFor();
    await focusIs(/^Objektliste$/, "knappen til listen");
  });

  it("justerer en glider med piltaster, Page Up, Home og End", async () => {
    await seed(["a = 1"]);
    await openList();
    const slider = t.page.getByRole("slider", { name: "Glider a" }).last();
    await slider.focus();
    const value = async () => (await t.named("a")).slider;
    const { step, min, max } = await value();
    const becomes = (wanted) =>
      t.until(async () => Math.abs((await value()).value - wanted) < 1e-9, `verdien ${wanted}`);
    await press("ArrowRight");
    await becomes(1 + step);
    await press("PageUp");
    await becomes(1 + 11 * step);
    await press("Home");
    await becomes(min);
    await press("End");
    await becomes(max);
  });

  it("bruker verktøy med objekter fra listen og punkter skrevet med koordinater", async () => {
    await seed(["A = (0, 0)", "B = (2, 1)"]);
    await t.app("Geometri");
    await t.tool("Linjestykke");
    await openList();
    await focusIs(/^Punkt A/, "første punkt");
    await press("Enter");
    await announced(/Venter på mer.*Punkt A/);
    await press("ArrowDown");
    await press("Enter");
    await t.until(async () => (await t.objects()).some((o) => o.kind === "segment"), "linjestykket");
    await announced(/Laget: Linjestykke .* fra A til B/);

    await t.tool("Punkt");
    await openList();
    const list = t.page.locator(".a11y-navigator");
    await list.getByRole("textbox", { name: "x" }).fill("-3");
    await list.getByRole("textbox", { name: "y" }).fill("1.5");
    await press("Enter");
    await t.until(
      async () => (await t.objects()).some((o) => o.text.endsWith("= (-3, 1.5)")),
      "punktet fra koordinatene",
    );
  });

  it("flytter punkter i 3D fra objektlisten, også i høyden", async () => {
    await seed(["P = (1, 1, 0)"]);
    await t.app("3D");
    await t.page.locator(".space[data-quality]").waitFor();
    await t.page.locator(".space canvas").focus();
    await press("Enter");
    await focusIs(/^Punkt P i \(1, 1, 0\)$/, "punktet");
    await press("Enter");
    await press("PageUp");
    await t.until(async () => /^P = \(1, 1, [1-9]/.test(await position("P")), "løftet");
    await press("ArrowLeft");
    await t.until(async () => !/^P = \(1, /.test(await position("P")), "flyttet");
  });

  it("holder fokus i dialoger og gir det tilbake", async () => {
    const file = t.page.getByRole("button", { name: /^Arkiv:/ });
    await file.focus();
    await press("Enter");
    const item = t.page.getByRole("menuitem", { name: "Innstillinger …" });
    await item.waitFor();
    await item.focus();
    await press("Enter");
    await t.dialog("Innstillinger").waitFor();
    await t.idle();
    for (let i = 0; i < 25; i++) {
      await tab();
      assert.ok(
        await t.page.evaluate(() => {
          const e = document.activeElement;
          return e === document.body || e.closest("dialog") !== null;
        }),
        "fokus slapp ut av dialogen",
      );
    }
    await press("Escape");
    await t.dialog("Innstillinger").waitFor({ state: "detached" });
    await focusIs(/^Arkiv:/, "fokus tilbake");
  });

  for (const app of ["Graf", "Geometri", "CAS", "Sannsynlighet", "Kalkulator", "3D"]) {
    it(`har synlig fokus og ingen tastaturfeller i ${app}`, async () => {
      await seed(["f(x) = x^2", "A = (1, 1)", "a = 2"]);
      await t.app(app);
      await t.page.evaluate(() => document.activeElement?.blur());
      await t.page.mouse.click(1279, 799);
      await t.page.evaluate(() => document.activeElement?.blur());
      const seen = new Set();
      let wrapped = false;
      await t.idle();
      for (let i = 0; i < 250 && !wrapped; i++) {
        await tab();
        const found = await t.page.evaluate(() => {
          const e = document.activeElement;
          if (!e || e === document.body) return null;
          e.dataset.visited ??= String(Math.random());
          // Fokuset kan vises på elementet selv eller på merkingen det styrer (regnearket).
          const shown = (n) => {
            const s = getComputedStyle(n);
            return (s.outlineStyle !== "none" && parseFloat(s.outlineWidth) >= 2) || n.matches(".sheet-editor, .splitter") || (n.matches(".inntasting input") && parseFloat(getComputedStyle(n.parentElement).outlineWidth) >= 2);
          };
          const box = e.getBoundingClientRect();
          return { id: e.dataset.visited, ok: shown(e) && box.width > 1 && box.height > 1, html: e.outerHTML.slice(0, 120) };
        });
        if (!found) continue;
        assert.ok(found.ok, `usynlig fokus: ${found.html}`);
        wrapped = seen.has(found.id) && seen.size > 5;
        seen.add(found.id);
      }
      assert.ok(wrapped, `Tab kom ikke rundt etter ${seen.size} elementer`);
    });
  }

  it("gir formler og rader en opplest etikett fra motoren", async () => {
    await t.type("f(x) = x^2 - 1/2");
    await t.page
      .getByRole("math", { name: /f av x er lik x i andre minus brøk: teller 1, nevner 2/ })
      .first()
      .waitFor();
    assert.ok((await t.page.locator("[data-row] .math math").count()) > 0, "MathML finnes");
    await announced(/Lagt til: Funksjonen f av x/);
    const description = t.page.locator("#graphics-description");
    await t.until(async () => /Grafikkfeltet viser x fra .* 1 objekt/.test(await description.textContent()), "oppsummeringen");
    await t.app("CAS");
    const field = t.page.getByRole("combobox", { name: "CAS-inntasting for rad 1" });
    await field.fill("sqrt(8)");
    await submit(field);
    await announced(/Rad 1: 2 ganger kvadratroten av 2|Rad 1: 2 kvadratroten av 2/);
  });
}

// Visning.

/** Kontrasten mellom to farger skrevet som `#rrggbb`. */
function contrast(a, b) {
  const luminance = (hex) => {
    const [r, g, bl] = [1, 3, 5].map((i) => {
      const c = parseInt(hex.slice(i, i + 2), 16) / 255;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * bl;
  };
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (high + 0.05) / (low + 0.05);
}

const tokens = (names) =>
  t.page.evaluate((names) => {
    const css = getComputedStyle(document.documentElement);
    return Object.fromEntries(names.map((n) => [n, css.getPropertyValue(`--${n}`).trim()]));
  }, names);

function visualTests() {
  for (const theme of ["light", "dark"]) {
    for (const more of [false, true]) {
      it(`har nok kontrast på objektfarger og fokusring (${theme}${more ? ", høy kontrast" : ""})`, async () => {
        await t.emulateMedia({ colorScheme: theme, contrast: more ? "more" : "no-preference" });
        const objects = [1, 2, 3, 4, 5, 6].map((n) => `obj-${n}`);
        const other = ["ink", "muted", "axis", "axis-label", "geo-ink", "geo-dependent", "focus"];
        const found = await tokens([...objects, ...other, "surface", "panel", "accent-soft", "bar"]);
        // Objektfargene bærer også etiketter, så de skal holde kravet til tekst.
        for (const name of [...objects, "ink", "muted", "axis-label", "geo-ink", "geo-dependent"]) {
          for (const back of ["surface", "panel"]) {
            const ratio = contrast(found[name], found[back]);
            assert.ok(ratio >= (more ? 7 : 4.5), `${name} mot ${back}: ${ratio.toFixed(2)}`);
          }
        }
        // Aksene og aksenavnene i 3D tegnes i --axis (blekk, A42); stilarket lastes sammen med 3D-visningen.
        await t.app("3D");
        await t.page.locator(".space canvas").waitFor();
        for (const [name, value] of Object.entries(await tokens(["axis"]))) {
          const ratio = contrast(value, found.surface);
          assert.ok(ratio >= 4.5, `${name}: ${ratio.toFixed(2)}`);
        }
        for (const back of ["surface", "panel", "accent-soft"]) {
          const ratio = contrast(found.focus, found[back]);
          assert.ok(ratio >= 3, `fokusringen mot ${back}: ${ratio.toFixed(2)}`);
        }
        assert.ok(contrast(found.focus, found.bar) >= 3, "fokusringen i topplinjen");
        await t.emulateMedia({ colorScheme: "light", contrast: "no-preference" });
      });
    }
  }

  it("består axe også med høy kontrast", async () => {
    for (const theme of ["light", "dark"]) {
      await t.emulateMedia({ colorScheme: theme, contrast: "more" });
      await SCENARIOS.Graf(`${theme} høy kontrast: Graf`);
      await t.reset();
    }
    await t.emulateMedia({ colorScheme: "light", contrast: "no-preference" });
  });

  it("har trykkflater på minst 24 × 24 piksler", async () => {
    const small = () =>
      t.page.evaluate(() => {
        const found = [];
        const all = document.querySelectorAll(
          'button, a[href], select, input, summary, [role="slider"], [role="separator"][tabindex]',
        );
        for (let e of all) {
          // Delelinjen (12 px) står alene i mellomrommet mellom panelene, så WCAG 2.5.8 sitt unntak for avstand gjelder.
          if (e.matches(".sheet-editor, .skip-link, .panel-splitter")) continue;
          if (e.matches('input[type="checkbox"], input[type="radio"]')) e = e.closest("label") ?? e;
          const box = e.getBoundingClientRect();
          // Skjulte og visuelt skjulte elementer har ingen trykkflate.
          if (box.width <= 1 || box.height <= 1) continue;
          if (getComputedStyle(e).visibility === "hidden") continue;
          if (box.width < 23.5 || box.height < 23.5) {
            found.push(`${e.outerHTML.slice(0, 90)} ${box.width.toFixed(0)}×${box.height.toFixed(0)}`);
          }
        }
        return found;
      });
    const wrong = [];
    for (const name of ["Graf", "Geometri", "3D", "CAS", "Sannsynlighet", "Kalkulator", "Regneark", "Verditabell", "Dialog innstillinger", "Dialog egenskaper"]) {
      await t.reset();
      const keep = recorded.sizes;
      await SCENARIOS[name](`mål: ${name}`);
      recorded.sizes = keep;
      wrong.push(...(await small()).map((s) => `${name}: ${s}`));
    }
    assert.deepEqual(wrong, []);
  });

  for (const [width, height] of [[640, 400], [320, 640]]) {
    it(`taper ikke innhold ved ${width} × ${height} (forstørret visning)`, async () => {
      await t.page.setViewportSize({ width, height });
      await seed(["f(x) = x^2 - 3", "A = (1, 2)"]);
      for (const name of ["Graf", "Geometri", "CAS", "Sannsynlighet", "Kalkulator", "3D"]) {
        await t.app(name);
        const over = await t.page.evaluate(
          () => document.scrollingElement.scrollWidth - window.innerWidth,
        );
        assert.ok(over <= 1, `${name}: ${over} px vannrett rulling`);
        const panels = t.page.locator(".workspace > .panel");
        for (let i = 0; i < (await panels.count()); i++) {
          await panels.nth(i).scrollIntoViewIfNeeded();
          const box = await panels.nth(i).boundingBox();
          assert.ok(box.height >= 300 && box.x >= -1 && box.x + box.width <= width + 1, `${name}: panel ${i}`);
        }
      }
      await t.menu("Innstillinger …");
      const box = await t.dialog("Innstillinger").boundingBox();
      assert.ok(box.x >= 0 && box.x + box.width <= width && box.height <= height, "dialogen får plass");
    });
  }

  it("skalerer til 200 % med skriftstørrelsen", async () => {
    await t.menu("Innstillinger …");
    const box = t.dialog("Innstillinger");
    await box.getByRole("tab", { name: "Lesing og syn" }).click();
    await box.getByRole("combobox", { name: "Skriftstørrelse" }).selectOption("28");
    await box.getByRole("button", { name: "Bruk", exact: true }).click();
    await t.until(
      () => t.page.evaluate(() => Math.abs(Number(document.documentElement.style.zoom) - 2) < 1e-6),
      "200 %",
    );
    await t.menu("Innstillinger …");
    await t.dialog("Innstillinger").getByRole("tab", { name: "Lesing og syn" }).click();
    await t.dialog("Innstillinger").getByRole("combobox", { name: "Skriftstørrelse" }).selectOption("14");
    await t.dialog("Innstillinger").getByRole("button", { name: "Bruk", exact: true }).click();
  });

  it("skiller objekter med form og mønster som standard, og kan slås av", async () => {
    await seed(["f(x) = x", "g(x) = -x"]);
    assert.equal(await t.page.locator(".dot[data-shape]").count(), 2);
    const shapes = await t.page.locator(".dot").evaluateAll((all) => all.map((e) => e.dataset.shape));
    assert.notEqual(shapes[0], shapes[1]);
    await t.menu("Innstillinger …");
    const box = t.dialog("Innstillinger");
    await box.getByRole("tab", { name: "Lesing og syn" }).click();
    await box.getByRole("switch", { name: "Skill objekter med mønster og form" }).click();
    await box.getByRole("button", { name: "Bruk", exact: true }).click();
    await t.until(async () => (await t.page.locator(".dot[data-shape]").count()) === 0, "uten former");
  });

  it("animerer i rolige hopp når mindre bevegelse er ønsket", async () => {
    await t.emulateMedia({ reducedMotion: "reduce" });
    await seed(["a = 1"]);
    const values = [];
    await t.idle();
    await t.page.getByRole("button", { name: "Start animasjon av a" }).click();
    // Her måles det over tid. På en travel maskin varer målingen lenger, så grensen følger den:
    // ett hopp i sekundet, utgangsverdien og ett for hvor målingen begynte.
    const started = Date.now();
    while (Date.now() - started < 1600) {
      values.push((await t.named("a")).slider.value);
      await new Promise((done) => setTimeout(done, 50));
    }
    const allowed = Math.floor((Date.now() - started) / 1000) + 2;
    await t.page.getByRole("button", { name: "Stopp animasjon av a" }).click();
    assert.ok(new Set(values).size <= allowed, `${new Set(values).size} verdier, ventet ≤ ${allowed}`);
    await t.emulateMedia({ reducedMotion: "no-preference" });
  });
}
