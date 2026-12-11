// Skjermbilder av Python-arbeidsområdet fra den kjørende appen: Python, PythonFeil, PythonInput,
// PythonLettlest, PythonStorskjerm og MorkPython (se docs/design/system/README.md). Kjøres med
//   pnpm -C ui build && (cd ui && node e2e/skjermbilder-python.mjs [mappe])
import { mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { PYTHON_DEFAULTS, start } from "./python-harness.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const dir = resolve(process.argv[2] ?? resolve(here, ".skjermbilder"));
mkdirSync(dir, { recursive: true });

const PLOT = `import numpy as np
import matplotlib.pyplot as plt

x = np.linspace(-2, 2, 50)
plt.plot(x, x**2, label="f")
plt.plot(x, x**3, label="g")
plt.title("To funksjoner")
plt.legend()
plt.show()
print("Ferdig tegnet")`;

const t = await start();
const shot = async (name) => {
  await t.page.evaluate(() => document.activeElement?.blur?.());
  await t.page.mouse.move(0, 0);
  await t.page.waitForTimeout(300);
  const path = resolve(dir, `${name}.png`);
  await t.page.screenshot({ path });
  console.log(path);
};
async function settings(change) {
  await t.rpc("set_app_settings", {
    settings: {
      ...(await t.rpc("app_settings")),
      python: PYTHON_DEFAULTS,
      largeScreen: false,
      pythonFigures: "asPython",
      ...change,
    },
  });
  await t.page.reload();
  await t.idle();
  await t.app("Python");
  await t.ready();
  await t.page.setViewportSize({ width: 1440, height: 900 });
}
try {
  await t.fresh();
  await t.page.setViewportSize({ width: 1440, height: 900 });
  await shot("python-tom");
  for (const [scheme, tag] of [
    ["light", "lys"],
    ["dark", "mork"],
  ]) {
    await t.emulateMedia({ colorScheme: scheme });
    await t.setCode(PLOT);
    await t.run();
    await t.finished();
    await shot(`python-figur-${tag}`);
  }
  await t.emulateMedia({ colorScheme: "light" });
  await settings({ pythonFigures: "readable" });
  await t.setCode(PLOT);
  await t.run();
  await t.finished();
  await shot("python-lettlest");
  await settings({});
  await t.setCode("radius = 2\nprint(3.14 * raduis**2)");
  await t.run();
  await t.finished();
  await shot("python-feil");
  await t.setCode('navn = input("Hva heter du? ")\nprint("Hei,", navn)');
  await t.run();
  await t.answerField().waitFor();
  await shot("python-input");
  await t.page.getByRole("button", { name: "Stopp" }).click();
  await t.finished();
  await settings({ largeScreen: true });
  await t.setCode(
    '# Gjennomsnitt av målingene\nmalinger = [3, 7, 12, 5]\nsummen = 0\nfor m in malinger:\n    summen += m\nprint("Summen er", summen)\nprint("Gjennomsnitt:", summen / len(malinger))',
  );
  await t.run();
  await t.finished();
  await shot("python-storskjerm");
} finally {
  await t.stop();
}
