// Skjermbilder av hvert arbeidsområde i lyst og mørkt tema, 1440 × 900, fra den kjørende appen. De er
// bildene av designet (docs/design/system/); de tegnede flatene og referansebildene er fjernet. Kjøres med
//   pnpm -C ui build && (cd ui && node e2e/skjermbilder.mjs [mappe])
// Standardmappen er ui/e2e/.skjermbilder/ (ligger i .gitignore). Filnavn: <app>-<lys|mork>.png.
// Eksempelinnhold: to funksjoner og noen regnerader i CAS; de andre områdene vises som de starter.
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
  const names = (await t.tabs().getByRole("tab").allInnerTexts())
    .map((s) => s.trim())
    .filter(Boolean);

  // Eksempelinnhold.
  await t.show("CAS");
  await t.type("f(x) = x^2 - 2");
  await t.type("g(x) = sin(x)");
  if (names.includes("CAS")) {
    await t.app("2D");
    // Rad 1 og 2 er f og g over.
    for (const [row, text] of [
      [3, "h(x) := x^3 - 3x"],
      [4, "Derivert(h)"],
      [5, "Løs(h(x) = 0)"],
    ]) {
      const field = t.page.getByRole("combobox", {
        name: new RegExp(`CAS-inntasting for rad ${row}$`),
      });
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

  for (const [scheme, tag] of [
    ["light", "lys"],
    ["dark", "mork"],
  ]) {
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
  // Visning-menyen åpen over CAS.
  await t.emulateMedia({ colorScheme: "light" });
  await t.show("CAS");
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
    await t.app("2D");
    await t.page.getByRole("combobox", { name: /CAS-inntasting for rad 2$/ }).focus();
    await shot("cas-aktiv-lys");
  }
  // Menyen «Flere» (med analysene) og Verditabell på funksjonen f på rad 1.
  await t.show("CAS");
  await t.casMenu(1);
  await shot("analyser-lys");
  await t.page.keyboard.press("Escape");
  await t.show("Verditabell");
  await shot("verditabell-lys");
  await t.show("CAS");
  // Egenskaper som visning i CAS-panelet.
  await t.casProperties(1);
  await shot("egenskaper-lys");
  await t.properties().getByRole("button", { name: "Ferdig" }).click();

  // Verktøyene: trekant med omsirkel, aktivt verktøy, variantmeny, Alle verktøy og Steg for steg.
  await t.reset();
  await t.show("Verktøy");
  await t.typeAll(
    "A = (-5, -2)",
    "B = (-1, -2)",
    "C = (-4, 2)",
    "poly1 = Mangekant(A, B, C)",
    "a = Linjestykke(A, B)",
    "s = Sirkel(A, B, C)",
  );
  await t.tool("Midtpunkt");
  await t.click(-5, -2);
  await shot("geometri-verktoy-lys");
  await t.tool("Sirkel");
  await shot("geometri-varianter-lys");
  await t.page.keyboard.press("Escape");
  await t.press(t.page.getByRole("button", { name: "Alle verktøy", exact: true }));
  await shot("geometri-alle-verktoy-lys");
  await t.press(
    t.page.getByRole("dialog", { name: "Alle verktøy" }).getByRole("button", { name: "Lukk" }),
  );
  await t.tool("Mangekant");
  await t.show("Steg for steg");
  await shot("geometri-steg-lys");
  await t.press(t.page.getByRole("button", { name: "Tilbake til CAS", exact: true }));

  // 3D: kule, flate og kube.
  await t.app("3D");
  await t.typeAll("f(x, y) = (x^2 - y^2) / 8 - 2", "M = (-2, 2, 2)", "k = Kule(M, 1.5)");
  await t.page.locator(".space[data-quality=fine]").waitFor();
  await shot("3d-lys");
  if (t.errors.length) console.error(t.errors);
} finally {
  await t.stop();
}
