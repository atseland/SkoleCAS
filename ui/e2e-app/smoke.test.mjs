import assert from "node:assert/strict";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { after, before, describe, it } from "node:test";
import { assertWebviewVisible, startApp, SHOTS } from "./app.mjs";
import { contentIn, decodePng } from "./png.mjs";

let app;
let b;

/** Vent på en tilstand (ikke på tid) til den er sann. */
const until = (what, check, timeout = 30_000) =>
  b.waitUntil(check, { timeout, timeoutMsg: `ventet på: ${what}`, interval: 100 });
const tab = (name) => b.$(`//*[@role="tab"][normalize-space()="${name}"]`);
const field = (row) => b.$(`[aria-label="CAS-inntasting for rad ${row}"]`);
/** Svaret i en CAS-rad. Det vises som MathML (brøk), så teksten er tallene uten skilletegn: «712». */
const answer = (row) =>
  b.execute(
    (n) =>
      (
        document.querySelectorAll(".cas-row")[n - 1]?.querySelector("output")?.textContent ?? ""
      ).replace(/\s/g, ""),
    row,
  );

describe("den ekte Tauri-appen (WKWebView)", () => {
  before(
    async () => {
      app = await startApp();
      b = app.browser;
    },
    { timeout: 120_000 },
  );
  after(() => app?.stop());

  it("laster den innebygde UI-en med Tauri-IPC, ikke devUrl", async () => {
    const info = await b.execute(() => ({
      url: location.href,
      ipc: typeof window.__TAURI_INTERNALS__?.invoke,
      agent: navigator.userAgent,
      stored: localStorage.length,
    }));
    assert.equal(info.stored, 0, "webviewens lagring er ikke isolert fra dev-kjøringer");
    assert.equal(info.ipc, "function", "Tauri-IPC finnes ikke");
    assert.ok(!info.url.includes("localhost:1420"), `lastet devUrl: ${info.url}`);
    assert.match(info.agent, process.platform === "win32" ? /Edg\// : /AppleWebKit/);
  });

  it("skriver en CAS-rad og får svaret", async () => {
    const input = await field(1);
    await input.waitForDisplayed();
    await input.setValue("1/3 + 1/4");
    await b.keys("Enter");
    await until("svaret 7/12", async () => /7.?12/.test(await answer(1)));
  });

  it("3D-lerretet (WebGL) har innhold i skjermbildet", async () => {
    await assertWebviewVisible(b);
    await (await tab("3D")).click();
    await (await b.$(".space[data-quality]")).waitForExist();
    // 3D-flaten har sin egen CAS-logg (to flater), så raden er den første der.
    const input = await field(1);
    await input.waitForDisplayed();
    await input.setValue("z = x^2 + y^2");
    await b.keys("Enter");
    await until("ett nett tegnet i full oppløsning", () =>
      b.execute(() => {
        const space = document.querySelector(".space");
        return space?.dataset.quality === "fine" && space.dataset.meshes === "1";
      }),
    );

    // Lerretet har en ekte WebGL-kontekst (getContext gir den eksisterende, ikke en ny).
    const gl = await b.execute(() => {
      const canvas = document.querySelector(".space canvas");
      const context = canvas.getContext("webgl2") ?? canvas.getContext("webgl");
      return context ? String(context.getParameter(context.VERSION)) : null;
    });
    assert.ok(gl, "lerretet har ingen WebGL-kontekst");
    console.log(`WebGL: ${gl}`);

    // Skjermbildet av hele vinduet, og utsnittet der lerretet står.
    const full = Buffer.from(await b.takeScreenshot(), "base64");
    mkdirSync(SHOTS, { recursive: true });
    const file = path.join(SHOTS, "3d.png");
    writeFileSync(file, full);
    const rect = await b.execute(() => {
      const r = document.querySelector(".space canvas").getBoundingClientRect();
      return { x: r.x, y: r.y, w: r.width, h: r.height, wide: innerWidth };
    });
    const png = decodePng(full);
    const scale = png.width / rect.wide;
    const content = contentIn(png, {
      x: Math.round(rect.x * scale),
      y: Math.round(rect.y * scale),
      w: Math.round(rect.w * scale),
      h: Math.round(rect.h * scale),
    });
    console.log(
      `skjermbilde ${file}: ${png.width}x${png.height}, lerret ${JSON.stringify(content)}`,
    );
    // Et tomt eller svart lerret er én flat farge; en tegnet flate gir mange farger og en merkbar andel.
    assert.ok(content.colors > 20, `lerretet har ${content.colors} farger`);
    assert.ok(
      content.share > 0.01,
      `bare ${(content.share * 100).toFixed(2)} % av lerretet avviker fra bakgrunnen`,
    );
  });

  it("viser «Om SkoleCAS» med NOTICE fra Arkiv, og skallet åpner bare lenkene i NOTICE", async () => {
    const notice = readFileSync(new URL("../../NOTICE", import.meta.url), "utf8");
    await (await b.$("button.filknapp")).click();
    await (await b.$('//*[@role="menuitem"][contains(normalize-space(), "Om SkoleCAS")]')).click();
    const box = await b.$('//dialog[@open][.//h2[normalize-space()="Om SkoleCAS"]]');
    await box.waitForDisplayed();
    const text = await box.getText();
    for (const line of notice.split("\n").filter((l) => l.trim())) {
      assert.ok(text.includes(line.trim()), `mangler «${line}»`);
    }
    const repo = "https://github.com/atseland/SkoleCAS";
    assert.ok(await (await box.$(`a[href="${repo}"]`)).isExisting(), "lenken til repoet");
    // Lenken klikkes ikke (den ville åpnet nettleseren); en annen adresse avvises av skallet.
    const refused = await b.execute(() =>
      window.__TAURI_INTERNALS__.invoke("open_notice_link", { url: "https://example.com" }).then(
        () => "åpnet",
        (e) => e?.code ?? String(e),
      ),
    );
    assert.equal(refused, "app.badLink");
    await b.keys("Escape");
    await box.waitForDisplayed({ reverse: true });
  });
});
