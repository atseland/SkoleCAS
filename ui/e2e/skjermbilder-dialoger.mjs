// Skjermbilder av dialoger og menyer, 1440 × 900, fra den kjørende appen (se docs/design/system/README.md).
//   pnpm -C ui build && (cd ui && node e2e/skjermbilder-dialoger.mjs [mappe] [utvalg])
// Standardmappen er ui/e2e/.skjermbilder/dialoger/. Utvalg: kommaskilt liste med navn (ellers alle).
import { mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { start } from "./harness.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const dir = resolve(process.argv[2] ?? resolve(here, ".skjermbilder/dialoger"));
const only = process.argv.at(3)?.split(",");
mkdirSync(dir, { recursive: true });

const t = await start();

const shot = async (name) => {
  if (only && !only.includes(name)) return;
  await t.page.waitForTimeout(250);
  const path = resolve(dir, `${name}.png`);
  await t.page.screenshot({ path });
  console.log(path);
};
const want = (name) => !only || only.includes(name);

try {
  await t.reset();
  await t.page.setViewportSize({ width: 1440, height: 900 });
  await t.emulateMedia({ colorScheme: "light" });
  await t.show("CAS");
  await t.type("f(x) = x^2 - 2");
  await t.type("g(x) = sin(x)");
  await t.type("A = (1, 2)");

  // Innstillinger.
  if (
    [
      "Innstillinger",
      "InnstillingerRegning",
      "InnstillingerGrafikk",
      "InnstillingerPython",
      "InnstillingerLesing",
    ].some(want)
  ) {
    await t.menu("Innstillinger …");
    const box = t.dialog("Innstillinger");
    await box.waitFor();
    await shot("Innstillinger");
    for (const [tab, name] of [
      ["Regning", "InnstillingerRegning"],
      ["Grafikk", "InnstillingerGrafikk"],
      ["Python", "InnstillingerPython"],
      ["Lesing og syn", "InnstillingerLesing"],
    ]) {
      await box.getByRole("tab", { name: tab }).click();
      await shot(name);
    }
    await box.getByRole("button", { name: "Avbryt" }).click();
    await t.closed(box);
  }

  // Kommandohjelp.
  if (want("Kommandohjelp")) {
    await t.menu("Hjelp og hurtigtaster …").catch(() => {});
    const box = t.dialog("Kommandohjelp");
    await box.waitFor();
    await box.getByRole("searchbox").or(box.getByRole("textbox")).first().fill("sirkel");
    await shot("Kommandohjelp");
    await box.getByRole("button", { name: "Lukk", exact: true }).last().click();
    await t.closed(box);
  }

  // Eksporter.
  if (want("Eksporter")) {
    await t.menu("Eksporter …");
    const box = t.dialog("Eksporter");
    await box.waitFor();
    await shot("Eksporter");
    await box.getByRole("button", { name: "Lukk", exact: true }).click();
    await t.closed(box);
  }

  // Matematisk tastatur i CAS (bildet heter fortsatt TastaturGraf) og Kalkulator.
  if (want("TastaturGraf") || want("TastaturKalkulator")) {
    await t.show("CAS");
    await t.page
      .getByRole("button", { name: /Matematisk tastatur/ })
      .first()
      .click();
    await shot("TastaturGraf");
    await t.page
      .getByRole("button", { name: /Matematisk tastatur/ })
      .first()
      .click();
    await t.app("Kalkulator");
    await t.page
      .getByRole("button", { name: /Matematisk tastatur/ })
      .first()
      .click();
    await shot("TastaturKalkulator");
    await t.page
      .getByRole("button", { name: /Matematisk tastatur/ })
      .first()
      .click();
  }

  // Arkiv-menyen.
  if (want("Arkiv")) {
    await t.show("CAS");
    await t.page.getByRole("button", { name: /^(Arkiv|File):/ }).click();
    await shot("Arkiv");
    await t.page.keyboard.press("Escape");
  }

  // Gi nytt navn.
  if (want("GiNyttNavn")) {
    // Radmenyen er «Flere» under CAS-raden til f.
    await t.casMenu(1);
    await shot("Hoyreklikk");
    await t.page.getByRole("menuitem", { name: "Gi nytt navn …" }).click();
    await shot("GiNyttNavn");
    await t.page.keyboard.press("Escape");
  }

  // Lag nytt verktøy og Lagre endringene.
  if (want("LagVerktoy")) {
    await t.show("Verktøy");
    await t.menu("Lag nytt verktøy …").catch(() => {});
    await shot("LagVerktoy");
    await t.page.keyboard.press("Escape");
  }
  if (want("LagreEndringene")) {
    await t.show("CAS");
    await t.page.getByRole("button", { name: /Arkiv/ }).click();
    await t.page.getByRole("menuitem", { name: "Ny", exact: true }).click();
    await shot("LagreEndringene");
    await t.page.keyboard.press("Escape");
  }
} finally {
  await t.stop();
}
