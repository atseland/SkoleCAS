// Felles for a11y-filene: axe-sjekken, tilstandene (SCENARIOS) og oppsettet rundt testene.
// `a11y-axe.test.mjs` kjører axe på alle tilstandene i begge temaer; `a11y.test.mjs` har tastatur,
// skjermleser og visning. Delt i to så de kan gå samtidig (`pnpm e2e:files`).
//
// `A11Y_RECORD=fil.json` skriver bare ned funnene uten å feile; brukes til å måle før og etter. Hver
// fil skriver sin egen: `fil.a11y-axe.json` og `fil.a11y.json`.
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { basename } from "node:path";
import { after, afterEach, before, beforeEach, describe } from "node:test";
import { GL, injectAxe, start } from "./harness.mjs";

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

/** Testoppsettet; settes av `suite` (og leses i filene som en levende binding). */
export let t;
export const recorded = {};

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

export async function seed(lines = SEED) {
  for (const text of lines) await t.rpc("eval_input", { text });
  await reload();
}

async function reload() {
  await t.reload();
  await t.page.getByRole("combobox", { name: "Inntasting" }).waitFor();
}

/** En tast sendes først når grensesnittet er ledig; ellers kan den treffe det forrige bildet. */
export const submit = async (field, key = "Enter") => {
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

export const SCENARIOS = {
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

/** Testgruppen «Universell utforming» med oppsettet rundt hver test; `body` legger til testene. */
export function suite(body) {
  describe("Universell utforming", () => {
    before(async () => (t = await start({ args: GL })), { timeout: 600_000 });
    after(async () => {
      if (RECORD) {
        const file = basename(process.argv[1] ?? "a11y", ".test.mjs");
        writeFileSync(RECORD.replace(/(\.json)?$/, `.${file}$1`), JSON.stringify(recorded, null, 1));
      }
      await t?.stop();
    });
    // Hver test får en ny side med utgangsstørrelsen; medievalgene under følger med.
    beforeEach(() => t.reset());
    afterEach(async () => {
      await t.idle();
      assert.deepEqual(t.errors, [], "feil i konsollen");
    });
    body();
  });
}
