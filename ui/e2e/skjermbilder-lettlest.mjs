// Skjermbilder av hver figurtype som Lettlest kan tegne, «som i Python» og Lettlest hver for seg:
//   pnpm -C ui build && (cd ui && node e2e/skjermbilder-lettlest.mjs [mappe])
import { mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { CASES } from "./lettlest-cases.mjs";
import { PYTHON_DEFAULTS, start } from "./python-harness.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const dir = resolve(process.argv[2] ?? resolve(here, ".skjermbilder"));
mkdirSync(dir, { recursive: true });

const t = await start();
async function mode(pythonFigures) {
  await t.rpc("set_app_settings", {
    settings: {
      ...(await t.rpc("app_settings")),
      python: PYTHON_DEFAULTS,
      largeScreen: false,
      pythonFigures,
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
  for (const pythonFigures of ["asPython", "readable"]) {
    await mode(pythonFigures);
    for (const [name, code] of Object.entries(CASES)) {
      await t.setCode(code);
      await t.run();
      await t.finished();
      const path = resolve(
        dir,
        `lettlest-${name}-${pythonFigures === "readable" ? "lettlest" : "original"}.png`,
      );
      await t.page
        .locator(".python-figure")
        .last()
        .locator("img, svg.python-figure-svg")
        .screenshot({ path });
      console.log(path);
    }
  }
} finally {
  await t.stop();
}
