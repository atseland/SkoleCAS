// Skjermbilder av hvert arbeidsområde i lyst og mørkt tema, 1440 × 900, til sammenligning med
// docs/design/referanse/. Kjøres med
//   pnpm -C ui build && (cd ui && node e2e/skjermbilder.mjs [mappe])
// Standardmappen er ui/e2e/.skjermbilder/ (ligger i .gitignore). Filnavn: <app>-<lys|mork>.png.
// Eksempelinnhold: to funksjoner i Graf og noen rader i CAS; de andre områdene vises som de starter.
import { mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { start } from "./harness.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const dir = resolve(process.argv[2] ?? resolve(here, ".skjermbilder"));
mkdirSync(dir, { recursive: true });

const slug = (name) =>
  name
    .toLowerCase()
    .replace(/æ/g, "ae")
    .replace(/ø/g, "o")
    .replace(/å/g, "a")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");

const t = await start();
try {
  await t.reset();
  await t.page.setViewportSize({ width: 1440, height: 900 });
  const names = (await t.tabs().getByRole("tab").allInnerTexts()).map((s) => s.trim()).filter(Boolean);

  // Eksempelinnhold.
  await t.app("Graf");
  await t.type("f(x) = x^2 - 2");
  await t.type("g(x) = sin(x)");
  if (names.includes("CAS")) {
    await t.app("CAS");
    for (const [row, text] of [[1, "f(x) := x^3 - 3x"], [2, "Derivert(f)"], [3, "Løs(f(x) = 0)"]]) {
      const field = t.page.getByRole("combobox", { name: new RegExp(`CAS-inntasting for rad ${row}$`) });
      await field.fill(text);
      await t.idle();
      await field.press("Enter");
      await t.idle();
    }
  }

  // Regneark med noen celler.
  if (names.includes("Regneark")) {
    await t.app("Regneark");
    await t.page.getByRole("grid").first().click();
    await t.page.keyboard.type("1\t2\t3\n");
    await t.idle();
  }

  for (const [scheme, tag] of [["light", "lys"], ["dark", "mork"]]) {
    await t.emulateMedia({ colorScheme: scheme });
    for (const name of names) {
      await t.app(name);
      await t.page.evaluate(() => document.activeElement?.blur?.());
      await t.page.mouse.move(0, 0);
      await t.page.waitForTimeout(300);
      const path = resolve(dir, `${slug(name)}-${tag}.png`);
      await t.page.screenshot({ path });
      console.log(path);
    }
  }
  // Visning-menyen åpen over Graf.
  await t.emulateMedia({ colorScheme: "light" });
  await t.app("Graf");
  await t.press(t.page.getByRole("button", { name: "Visning", exact: true }));
  await t.page.mouse.move(0, 0);
  await t.page.screenshot({ path: resolve(dir, "visning-lys.png") });
  console.log(resolve(dir, "visning-lys.png"));
  const shot = async (name) => {
    await t.page.mouse.move(0, 0);
    await t.page.waitForTimeout(300);
    await t.page.screenshot({ path: resolve(dir, `${name}.png`) });
    console.log(resolve(dir, `${name}.png`));
  };
  // CAS med en aktiv rad og neste steg.
  if (names.includes("CAS")) {
    await t.app("CAS");
    await t.page.getByRole("combobox", { name: /CAS-inntasting for rad 2$/ }).focus();
    await shot("cas-aktiv-lys");
  }
  // Analyser-menyen og Verditabell på en funksjon i Graf.
  await t.app("Graf");
  const row = t.page.getByRole("listitem", { name: /^Objekt f\(x\)/ });
  await row.click({ position: { x: 5, y: 5 } });
  await t.press(row.locator("[data-analyze]"));
  await shot("analyser-lys");
  await t.page.keyboard.press("Escape");
  await t.show("Verditabell");
  await shot("verditabell-lys");
  await t.show("Utforsk");
  // Egenskaper som visning i Utforsk.
  await t.analyse("f", "Egenskaper …");
  await t.properties().waitFor();
  await shot("egenskaper-lys");
  await t.properties().getByRole("button", { name: "Ferdig" }).click();
  if (t.errors.length) console.error(t.errors);
} finally {
  await t.stop();
}
