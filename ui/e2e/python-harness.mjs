// Oppsett for Python-testene: SkoleCAS sin harness (motor, testserver og nettleser) med delappen
// Python framme, pluss hjelpere for editoren, Kjør og resultatfeltet. Én oppstart per testfil;
// testene bytter koden i editoren i stedet for å laste siden på nytt, så Pyodide starter én gang.
import { start as startApp } from "./harness.mjs";

/** Visningsvalgene slik Rust gir dem som standard (`PythonSettings`). */
export const PYTHON_DEFAULTS = {
  completion: true,
  completionKeywords: true,
  liveCheck: true,
  wrap: false,
  layout: "auto",
  verbosity: "summary",
  fontSize: 15,
  fontSizeLarge: 24,
  split: 50,
};

/**
 * Start appen med Python-delappen. `isolated: false` fjerner COOP/COEP fra alle svar, så siden
 * mangler delt minne (reserveveien for Stopp og input()).
 */
export async function start({ isolated = true, ...options } = {}) {
  const app = await startApp(options);
  const stopApp = app.stop;

  await app.reset({ start: null });
  if (!isolated) {
    await app.page.context().route("**/*", async (route) => {
      const response = await route.fetch();
      const headers = { ...response.headers() };
      delete headers["cross-origin-opener-policy"];
      delete headers["cross-origin-embedder-policy"];
      await route.fulfill({ response, headers });
    });
    await app.page.reload();
    await app.idle();
  }
  await app.app("Python");
  await ready();

  /** Vent til Python er klar (etter oppstart eller omstart). */
  async function ready() {
    await app.page.locator('.python-panel[data-phase="ready"]').waitFor({ timeout: 120_000 });
  }

  /** Bytt ut koden i editoren. */
  async function setCode(code) {
    const p = app.page;
    await p.locator(".cm-content").click();
    await p.keyboard.press("ControlOrMeta+a");
    await p.keyboard.press("Delete");
    // Lim inn i stedet for å skrive, så automatisk innrykk og parenteser ikke endrer koden.
    await p.evaluate((text) => {
      const data = new DataTransfer();
      data.setData("text/plain", text);
      document
        .querySelector(".cm-content")
        .dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true }));
    }, code);
  }

  const output = () => app.page.locator(".python-console");
  const panel = () => app.page.locator(".python-panel");
  let runs = 0;
  /** Trykk Kjør. Vent på resultatet med finished(). */
  async function run() {
    runs = Number(await panel().getAttribute("data-runs"));
    await app.page.getByRole("button", { name: /^Kjør main\.py$/ }).click();
  }
  /** Vent til kjøringen er ferdig og utskriften er tegnet. */
  const finished = () => app.page.locator(`.python-panel[data-runs="${runs + 1}"]`).waitFor();

  /** Tom motor, nytt dokument og ny side med Python framme: tom kode, tomme filer, standardvalg. */
  async function fresh() {
    await app.reset({ start: null });
    await app.rpc("set_app_settings", {
      settings: { ...(await app.rpc("app_settings")), python: PYTHON_DEFAULTS, largeScreen: false },
    });
    await app.page.reload();
    await app.idle();
    await app.app("Python");
    await ready();
  }

  /** Svarfeltet for input(). */
  const answerField = () => app.page.locator(".python-answer-form input");
  /** Det skjermleseren får lest (høflig region og varsler). */
  const spoken = () => app.page.locator('.python-panel [aria-live="polite"]');
  const alerted = () => app.page.locator('.python-panel [role="alert"]');

  return {
    ...app,
    get page() {
      return app.page;
    },
    setCode,
    output,
    panel,
    run,
    finished,
    ready,
    fresh,
    answerField,
    spoken,
    alerted,
    stop: stopApp,
  };
}
