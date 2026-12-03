// Universell utforming: axe-core (WCAG 2.1 A og AA) på alle visninger og dialoger i begge temaer.
//
// `A11Y_RECORD=fil.json` skriver bare ned funnene uten å feile; brukes til å måle før og etter.
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { GL, start } from "./harness.mjs";

const AXE = createRequire(import.meta.url).resolve("axe-core/axe.min.js");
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
  const page = t.page;
  // Overganger skal være ferdige før fargene måles.
  await page.waitForTimeout(250);
  if (!(await page.evaluate(() => "axe" in window))) await page.addScriptTag({ path: AXE });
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

// ---------------------------------------------------------------- tilstander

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
  await t.page.reload();
  await t.page.getByRole("combobox", { name: "Inntasting" }).waitFor();
}

const menu = async (item) => {
  await t.page.getByRole("button", { name: "Arkiv" }).click();
  await t.page.getByRole("menuitem", { name: item, exact: true }).click();
};
const dialog = (name) => t.page.getByRole("dialog", { name });
const panel = (name) =>
  t.page.getByRole("navigation", { name: "Paneler" }).getByRole("button", { name }).click();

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
    await t.page.waitForTimeout(200);
    await check(name);
    const field = t.page.getByRole("combobox", { name: "Inntasting" });
    await field.fill("h(x) = Q(x)");
    await field.press("Enter");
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
    await region.getByRole("tab").nth(1).click();
    await check(`${name}, tester`);
  },
  Kalkulator: async (name) => {
    await t.app("Kalkulator");
    const field = t.page.getByRole("combobox", { name: "Regnestykke" });
    await field.fill("sqrt(8) + 1/3");
    await field.press("Enter");
    await t.page.locator("output[data-exact]").first().waitFor();
    await check(name);
    await t.page.getByRole("button", { name: "Vis eller skjul tastaturet" }).click();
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
    await t.page.getByRole("button", { name: "Statistikk", exact: true }).click();
    await t.page.getByRole("dialog").locator("[data-stat]").first().waitFor();
    await check(`${name}, statistikkdialog`);
    const regression = t.page.getByRole("dialog").getByRole("button", { name: "Regresjon", exact: true });
    await regression.click();
    await t.page.waitForTimeout(300);
    await check(`${name}, regresjonsdialog`);
  },
  Verditabell: async (name) => {
    await seed(["f(x) = x^2 - 3", "g(x) = 2x"]);
    await panel("Tabell");
    await t.page.locator("table.value-table").first().waitFor();
    await check(name);
  },
  Verktøypanel: async (name) => {
    await t.app("Geometri");
    await t.page.getByRole("button", { name: "Perspektiver" }).click();
    await check(`${name} og perspektiver`);
  },
  "Meny, forslag og fullføring": async (name) => {
    await seed(["f(x) = x^2"]);
    await t.page.getByRole("button", { name: "Arkiv" }).click();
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
    await t.page.waitForTimeout(300);
    await check(`${name}: parameterhjelp`);
  },
  "Dialog innstillinger": async (name) => {
    await menu("Innstillinger …");
    await tabs(dialog("Innstillinger"), name);
  },
  "Dialog egenskaper": async (name) => {
    await seed(["a = 2", "A = (1, 2)"]);
    const { text } = await t.named("a");
    await t.page.getByRole("button", { name: `Meny for ${text}` }).click();
    await t.page.getByRole("menuitem", { name: "Innstillinger" }).click();
    await tabs(dialog(/^Egenskaper/), name);
  },
  "Dialog hjelp": async (name) => {
    await t.page.getByRole("button", { name: "Kommandohjelp" }).click();
    const box = dialog("Kommandohjelp");
    await box.waitFor();
    await t.page.waitForTimeout(300);
    await check(name);
  },
  "Dialog eksport": async (name) => {
    await seed(["f(x) = x^2"]);
    await menu("Eksporter …");
    await tabs(t.page.getByRole("dialog"), name);
    await t.page.keyboard.press("Escape");
    await menu("Skriv ut …");
    await t.page.getByRole("dialog").waitFor();
    await check(`${name}: utskrift`);
  },
  "Dialog eksamen": async (name) => {
    await menu("Start eksamensmodus …");
    const ask = dialog("Starte eksamensmodus?");
    await ask.waitFor();
    await check(`${name}: start`);
    await ask.getByRole("button", { name: "Start eksamensmodus" }).click();
    const banner = t.page.getByRole("region", { name: "Eksamensmodus" });
    await banner.waitFor();
    await t.page.evaluate(() => window.dispatchEvent(new Event("blur")));
    await t.page.evaluate(() => window.dispatchEvent(new Event("focus")));
    await t.page.locator(".exam-warning").waitFor();
    await check(`${name}: banner og varsel`);
    await banner.getByRole("button", { name: "Avslutt eksamensmodus" }).click();
    const end = dialog("Avslutte eksamensmodus?");
    await end.waitFor();
    await check(`${name}: slutt`);
    await end.getByRole("button", { name: "Avslutt eksamensmodus" }).click();
    await dialog("Eksamensmodus er avsluttet").waitFor();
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
    await t.page.reload();
    await dialog("Gjenopprette arbeid?").waitFor();
    await check(name);
  },
  "Dialog substituer": async (name) => {
    await t.app("CAS");
    await t.page.getByRole("button", { name: "Substituer", exact: true }).click();
    await dialog("Substituer").waitFor();
    await check(name);
  },
  "Dialog verktøyverdi": async (name) => {
    await t.app("Geometri");
    await t.tool("Sirkel med radius");
    await t.click(1, 1);
    await t.page.getByRole("dialog").waitFor();
    await check(name);
  },
};

describe("Universell utforming: axe", () => {
  before(async () => (t = await start({ args: GL })), { timeout: 600_000 });
  after(async () => {
    if (RECORD) writeFileSync(RECORD, JSON.stringify(recorded, null, 1));
    await t?.stop();
  });
  beforeEach(() => t.reset());
  afterEach(() => assert.deepEqual(t.errors, [], "feil i konsollen"));

  for (const theme of ["light", "dark"]) {
    describe(theme, () => {
      before(() => t.page.emulateMedia({ colorScheme: theme }));
      for (const [name, scenario] of Object.entries(SCENARIOS)) {
        it(name, () => scenario(`${theme}: ${name}`));
      }
    });
  }
});
