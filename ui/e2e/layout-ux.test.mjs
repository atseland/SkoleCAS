// Layout, navigasjon og verktøy: topplinjen, veiledningen i grafikkfeltet, skjermtastaturet,
// meldinger og menyer.
import assert from "node:assert/strict";
import { join } from "node:path";
import { after, afterEach, before, beforeEach, describe, it } from "node:test";
import { coordinates, GL, near, start } from "./harness.mjs";

let t;

describe("Layout og navigasjon", () => {
  before(async () => (t = await start({ args: GL })), { timeout: 600_000 });
  after(() => t?.stop());
  beforeEach(() => t.reset());
  afterEach(async () => {
    await t.idle();
    assert.deepEqual(t.errors, [], "feil i konsollen");
  });

  const size = async (width, height) => {
    await t.page.setViewportSize({ width, height });
    await t.idle();
  };
  const menu = async (item) => {
    await t.press(t.page.getByRole("button", { name: /^Arkiv:/ }));
    await t.press(t.page.getByRole("menuitem", { name: item, exact: true }));
  };
  const input = () => t.field();
  const keyboard = () => t.page.getByRole("region", { name: "Matematisk tastatur" });

  /** Det som ligger oppå hverandre, stikker utenfor eller ikke kan treffes i topplinjen. */
  const topbarProblems = () =>
    t.page.evaluate(() => {
      const found = [];
      const name = (e) => e.textContent.trim() || e.getAttribute("aria-label") || e.tagName;
      const parts = [
        ...document.querySelectorAll(".topbar-left > *, .apps [role=tab], .topbar-actions > *"),
      ];
      const boxes = parts.map((e) => [e, e.getBoundingClientRect()]);
      boxes.forEach(([a, p], i) => {
        if (p.left < -0.5 || p.right > document.documentElement.clientWidth + 0.5)
          found.push(`${name(a)} stikker utenfor`);
        for (const [b, q] of boxes.slice(i + 1)) {
          const across = Math.min(p.right, q.right) - Math.max(p.left, q.left);
          const down = Math.min(p.bottom, q.bottom) - Math.max(p.top, q.top);
          if (across > 0.5 && down > 0.5) found.push(`${name(a)} ligger over ${name(b)}`);
        }
        if (a.tagName === "BUTTON") {
          const hit = document.elementFromPoint(p.left + p.width / 2, p.top + p.height / 2);
          if (!a.contains(hit)) found.push(`${name(a)} kan ikke treffes`);
          if (a.scrollWidth > a.clientWidth + 1) found.push(`${name(a)} er klippet`);
        }
      });
      const apps = document.querySelector(".apps");
      if (apps.scrollWidth > apps.clientWidth + 1) found.push("app-velgeren må rulles");
      return found;
    });

  it("har en topplinje uten overlapp i smale og brede vinduer, på alle språk", async () => {
    // Et langt filnavn er det trangeste tilfellet.
    await t.rpc("eval_input", { text: "a = 1" });
    await t.rpc("test_set_dialog_path", {
      name: "en ganske lang oppgave om andregradsfunksjoner.skcas",
    });
    await t.page.keyboard.press("Control+s");
    await t.until(async () => /andregrads/.test(await t.page.title()), "lagringen");
    for (const language of ["nb", "nn", "en"]) {
      await size(1440, 900);
      await t.language(language);
      for (const width of [
        720, 761, 800, 900, 1000, 1024, 1100, 1139, 1140, 1200, 1239, 1240, 1280, 1440,
      ]) {
        await size(width, width < 1000 ? 600 : 800);
        assert.deepEqual(await topbarProblems(), [], `${language}, ${width} px`);
      }
    }
    await t.language("nb");
    // Toppfeltet velger form etter hvor mye plass innholdet faktisk får (normal, kompakt, brutt), ikke
    // etter vindusbredden. Harnessen zoomer med CSS-zoom på roten; layoutbredden blir da vindu / zoom,
    // som i appen (webview-zoom), og det er den toppfeltet måler. Med seks faner (uten Graf og
    // Geometri) får de plass på én linje også ved 720 px, så her sjekkes bare at ingenting overlapper.
    await size(720, 600);
    assert.deepEqual(await topbarProblems(), [], "720 × 600");
    const oneLine = () =>
      t.until(
        () =>
          t.page
            .locator(".topbar")
            .evaluate(
              (e) =>
                e.getBoundingClientRect().height /
                  (Number(document.documentElement.style.zoom) || 1) <
                70,
            ),
        "ett linjes toppfelt",
      );
    const view = async (largeScreen, fontSize) => {
      await t.rpc("set_app_settings", {
        settings: { ...(await t.rpc("app_settings")), largeScreen, fontSize },
      });
      await t.reload();
    };
    // Normal, Storskjerm (zoom 1,29: layoutbredde 1120 og 996) og Storskjerm + Stor tekst (zoom 1,57: 917 og 815).
    /** @type {[boolean, number, number[]][]} */
    const views = [
      [false, 14, [1440, 1280]],
      [true, 14, [1440, 1280]],
      [true, 18, [1440, 1280]],
    ];
    for (const [largeScreen, fontSize, widths] of views) {
      await view(largeScreen, fontSize);
      for (const width of widths) {
        await size(width, 800);
        await oneLine();
        assert.deepEqual(
          await topbarProblems(),
          [],
          `${width}, Storskjerm ${largeScreen}, tekst ${fontSize}`,
        );
        assert.equal(await t.tabs().getByRole("tab").count(), 6, "alle faner er der");
      }
    }
    await view(false, 14);
    await size(1440, 900);
    await size(800, 600);
    await t.app("Kalkulator");
    await t.page.getByRole("combobox", { name: "Regnestykke" }).waitFor();
  });

  it("viser hjelpepillen for valgt verktøy i grafikkfeltet", async () => {
    for (const [width, height] of [
      [800, 600],
      [1280, 800],
    ]) {
      await size(width, height);
      await t.show("Verktøy");
      // Området for opplesing står klart før verktøyet velges.
      const region = t.page.locator(".graphics .tool-guide [role=status]");
      // I CAS står verktøyene framme hele tiden, så Mangekant er fortsatt valgt i andre runde.
      if (width === 800) {
        assert.equal(await region.innerText(), "");
        await t.tool("Mangekant");
      }
      assert.match(await region.innerText(), /Mangekant[^]*Klikk hjørnene/);
      const guide = t.page.locator(".graphics .tool-guide");
      await guide.getByText("Klikk hjørnene og avslutt på det første.").waitFor();
      // Under 900 px står kortene under hverandre og siden ruller.
      await guide.scrollIntoViewIfNeeded();
      const [box, field] = [
        await guide.boundingBox(),
        await t.page.locator(".graphics").boundingBox(),
      ];
      assert.ok(
        box.x >= field.x && box.y >= field.y && box.x + box.width <= field.x + field.width + 0.5,
        `veiledningen stikker ut av grafikkfeltet: ${JSON.stringify({ box, field })}`,
      );
      assert.ok(box.y + box.height <= height, "veiledningen er under vinduskanten");
      // Teksten står ett sted.
      assert.equal(await t.page.getByText("Klikk hjørnene og avslutt på det første.").count(), 1);
    }
    await t.click(-2, -1);
    await t.click(2, -1);
    await t.page.locator(".tool-guide").getByText("2 valgt").waitFor();
    await t.press(t.page.locator(".tool-guide").getByRole("button", { name: "Avbryt" }));
    await t.page.locator(".tool-guide-picked").waitFor({ state: "detached" });
    await t.page.getByRole("button", { name: "Flytt", exact: true, pressed: true }).waitFor();
  });

  it("sier i hjelpepillen hva som er valgt og hva som er neste steg", async () => {
    await size(1280, 800);
    await t.show("Verktøy");
    await t.tool("Punkt");
    await t.click(0, 0);
    await t.click(3, 2);
    await t.tool("Linje");
    const region = t.page.locator(".graphics .tool-guide [role=status]");
    assert.equal(await region.getAttribute("aria-live"), "polite");
    // Før første klikk: den vanlige instruksen.
    assert.match(await region.innerText(), /Klikk to punkter/);
    await t.click(0, 0);
    await region.getByText("A er valgt. Velg ett punkt til.").waitFor();
    assert.equal(await t.page.getByText("Klikk to punkter.").count(), 0);
    if (process.env.PILL_SHOT)
      await t.page.locator(".graphics").screenshot({ path: process.env.PILL_SHOT });
    await t.click(3, 2);
    await t.page.locator(".tool-guide-picked").waitFor({ state: "detached" });
    // Verktøyet er ferdig og venter på et nytt par: instruksen er tilbake.
    await region.getByText("Klikk to punkter.").waitFor();
  });

  it("viser på CAS-raden i 3D at et skrevet objekt vises", async () => {
    // Før: synlighetsprikken på raden i Utforsk (3D). Nå eier CAS-raden objektet, og øyet viser det.
    await t.app("3D");
    await t.page.locator(".space[data-quality]").waitFor();
    await t.show("CAS");
    await t.casType("P = (1, 2, 3)");
    const eye = t.casEye(1);
    await t.until(async () => (await eye.getAttribute("aria-pressed")) === "true", "at P vises");
    assert.equal((await t.named("P")).kind, "point3");
  });

  it("viser objektets egen farge i feltet for egendefinert farge", async () => {
    await t.typeAll("f(x) = x", "g(x) = x + 1", "h(x) = x + 2");
    const { color } = (await t.named("h")) ?? {};
    const box = await t.casProperties("h(x) = x + 2");
    await t.press(box.getByRole("tab", { name: "Utseende" }));
    const chosen = await box.locator("input[name=color]:checked").getAttribute("value");
    assert.notEqual(chosen, "--obj-1", String(color));
    const expected = await t.page.evaluate(
      (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim(),
      chosen,
    );
    assert.equal(await box.locator("input[type=color]").inputValue(), expected);
  });

  it("lar hjelpepillen ligge over tegneflaten uten å flytte den, også når grafikkfeltet er smalt", async () => {
    const guide = t.page.locator(".graphics .tool-guide");
    const surface = () => t.canvas().boundingBox();
    await size(800, 600);
    await t.show("Verktøy");
    const whole = await surface();
    await t.tool("Mangekant");
    const chosen = await surface();
    // Pillen er et overlegg: figuren beholder størrelsen, og pillen holder seg inni kortet.
    assert.deepEqual([chosen.width, chosen.height], [whole.width, whole.height]);
    const [pill, card] = [
      await guide.boundingBox(),
      await t.page.locator(".graphics").boundingBox(),
    ];
    assert.ok(
      pill.x >= card.x && pill.x + pill.width <= card.x + card.width + 0.5,
      JSON.stringify({ pill, card }),
    );
    await t.click(-2, -1);
    await t.click(2, -1);
    await guide.getByText("2 valgt").waitFor();
    // Framdriften flytter ikke figuren midt i en konstruksjon.
    const after = await surface();
    assert.deepEqual([after.width, after.height], [chosen.width, chosen.height]);
    for (const language of ["nb", "nn", "en"]) {
      await t.language(language);
      await t.idle();
      for (const [width, height] of [
        [800, 600],
        [800, 800],
        [1000, 700],
        [720, 480],
      ]) {
        await size(width, height);
        const canvas = await surface();
        assert.ok(canvas.width > 200 && canvas.height > 150, `${language}, ${width} × ${height}`);
        const [box, field] = [
          await guide.boundingBox(),
          await t.page.locator(".graphics").boundingBox(),
        ];
        assert.ok(box.x >= field.x - 0.5 && box.x + box.width <= field.x + field.width + 0.5);
        assert.ok(await guide.getByRole("button").isVisible());
      }
    }
    await t.language("nb");
    await size(800, 600);
    // Klikkene treffer der de siktes etter at veiledningen har fått sin plass.
    await t.click(0, 2);
    await t.click(-2, -1);
    const corners = await t.until(async () => {
      const points = (await t.objects()).filter((o) => o.kind === "point");
      return points.length === 3 && points;
    }, "mangekanten");
    const found = corners.map(coordinates);
    for (const [i, [x, y]] of [
      [-2, -1],
      [2, -1],
      [0, 2],
    ].entries()) {
      near(found[i][0], x, 0.05);
      near(found[i][1], y, 0.05);
    }
    // `E2E_SHOTS=<mappe>` tar bildet.
    const shots = process.env.E2E_SHOTS;
    if (shots) await t.page.screenshot({ path: join(shots, "veiledning-800.png") });
    // Med god plass ligger veiledningen i hjørnet, og feltet beholder hele flaten.
    await size(1680, 900);
    const wide = await surface();
    await t.press(guide.getByRole("button", { name: "Avbryt" }));
    assert.deepEqual(await surface(), wide);
  });

  it("åpner ikke skjermtastaturet av seg selv med mus og tastatur, og husker valget", async () => {
    await input().click();
    await t.idle();
    assert.equal(await keyboard().count(), 0);
    await t.page.keyboard.press("Shift+Tab");
    await t.page.keyboard.press("Tab");
    await t.idle();
    assert.equal(await keyboard().count(), 0);

    const toggle = () => t.page.getByRole("button", { name: "Matematisk tastatur", exact: true });
    await t.press(toggle());
    await keyboard().waitFor();
    // Valget om å ha det framme gjelder også neste gang.
    await t.reload();
    assert.equal(await keyboard().count(), 0);
    await input().click();
    await keyboard().waitFor();
    await t.press(t.page.getByRole("button", { name: "Lukk tastaturet" }));
    await t.reload();
    await input().click();
    await t.idle();
    assert.equal(await keyboard().count(), 0);
  });

  /** Berøring av feltet, uten en berøringsskjerm i testen. */
  const touch = () =>
    input().evaluate((field) => {
      field.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, pointerType: "touch" }));
      field.focus();
      field.click();
    });

  it("åpner skjermtastaturet ved berøring til brukeren har lukket det", async () => {
    await touch();
    await keyboard().waitFor();
    await t.press(t.page.getByRole("button", { name: "Lukk tastaturet" }));
    await input().evaluate((field) => field.blur());
    await touch();
    await t.idle();
    assert.equal(await keyboard().count(), 0);
  });

  // Solid 2-grunnlaget (fase1-funn F6): Escape på en tast lukker tastaturet med første trykk, også
  // når fokus går tilbake til feltet (og `focusin` der) før valget er oppdatert.
  it("Escape på en tast i skjermtastaturet lukker det med én gang", async () => {
    await input().click();
    const toggle = t.page.getByRole("button", { name: "Matematisk tastatur", exact: true });
    await t.press(toggle);
    await keyboard().waitFor();
    await keyboard().getByRole("tab").first().focus();
    await t.page.keyboard.press("Escape");
    await t.idle();
    assert.equal(await keyboard().count(), 0, "tastaturet er lukket");
    assert.equal(
      await input().evaluate((el) => el === document.activeElement),
      true,
      "fokus tilbake i feltet",
    );
  });

  it("viser beskjeder over innholdet uten å flytte det, og lar dem forsvinne", async () => {
    await t.type("f(x) = x^2 + 1");
    const workspace = () => t.page.locator(".workspace").boundingBox();
    const before = await workspace();
    await t.analyse("f", "Nullpunkter");
    const message = t.page.getByRole("status").getByText("Grafen har ingen slike punkter.");
    await message.waitFor();
    assert.deepEqual(await workspace(), before);
    assert.equal(await t.page.getByRole("alert").count(), 0);
    await message.waitFor({ state: "detached" });
  });

  it("kvitterer for lagring", async () => {
    await t.type("a = 1");
    await t.rpc("test_set_dialog_path", { name: "kvittering.skcas" });
    await menu("Lagre");
    await t.page.getByRole("status").getByText("Lagret «kvittering».").waitFor();
  });

  it("fjerner inntastingsfeilen når feltet endres", async () => {
    // CAS godtar `h(x) = Q(x)` med Q som ukjent funksjon, så feilen lages med en uferdig inntasting.
    await input().fill("1 +");
    await t.idle();
    await input().press("Enter");
    const error = t.casError(1);
    await error.waitFor();
    await input().fill("");
    await error.waitFor({ state: "detached" });
    assert.equal(await input().getAttribute("aria-invalid"), "false");
  });

  it("har 3D-verktøyene ett sted, gruppert", async () => {
    await t.app("3D");
    await t.page.locator(".space[data-quality]").waitFor();
    // Ingen kolonne i 3D: verktøyene står i «Alle verktøy», fra «Verktøy» i korthodet, i grupper.
    assert.equal(await t.page.locator(".verktoykolonne").count(), 0);
    await t.press(t.page.getByRole("button", { name: "Verktøy", exact: true }));
    const all = t.page.getByRole("dialog", { name: "Alle verktøy", exact: true });
    for (const [group, names] of [
      ["Punkter", ["Punkt"]],
      ["Linjer og plan", ["Linje", "Plan gjennom 3 punkter"]],
      ["Romfigurer", ["Kule"]],
      ["Målinger", ["Volum"]],
    ]) {
      const section = all.locator("section", {
        has: t.page.getByRole("heading", { name: group, exact: true }),
      });
      for (const name of names) await section.getByRole("button", { name, exact: true }).waitFor();
    }
    await t.press(all.getByRole("button", { name: "Lukk" }));
    await t.tool("Kule");
    await t.page
      .locator(".space .tool-guide")
      .getByText("Velg sentrum og et punkt på kula.")
      .waitFor();
    await t.page.getByRole("button", { name: "Startvisning", exact: true }).waitFor();
  });

  it("gir nytt navn fra radmenyen og viser egenskapene med pen tittel", async () => {
    await t.type("f(x) = 0.5*x^2");
    await t.type("g(x) = x");
    // Menyen «Flere» under CAS-raden til f (rad 1).
    const open = (item) => t.casMenuItem(1, item);
    // Egenskaper åpnes med knappen på raden: i menyen med alle forslagene for f havner valget
    // utenfor vinduet (meldt til orkestratoren). Utenfor 3D er Egenskaper en dialog med navnet i
    // tittelen; formelen under tittelen fantes bare i Utforsk.
    const properties = await t.casProperties(1);
    await t.page.getByRole("dialog", { name: "Egenskaper for f" }).waitFor();
    await t.press(properties.getByRole("button", { name: "Ferdig" }));

    await open("Gi nytt navn …");
    const rename = t.page.getByRole("dialog", { name: "Gi f nytt navn" });
    const name = rename.getByRole("textbox", { name: "Navn" });
    await name.fill("g");
    await name.press("Enter");
    await rename.getByRole("alert").getByText("allerede i bruk").waitFor();
    await name.fill("p");
    await name.press("Enter");
    await rename.waitFor({ state: "detached" });
    await t.until(async () => await t.named("p"), "det nye navnet");
  });

  it("bytter språk straks i innstillingene, og «Avbryt» setter det tilbake", async () => {
    await menu("Innstillinger …");
    const box = t.page.getByRole("dialog", { name: "Innstillinger" });
    const language = box.getByRole("combobox", { name: "Språk i appen" });
    await language.focus();
    await language.selectOption("en");
    const english = t.page.getByRole("dialog", { name: "Settings" });
    await english.waitFor();
    // Feltet er det samme, med fokus.
    assert.equal(await t.page.evaluate(() => document.activeElement.tagName), "SELECT");
    await t.press(english.getByRole("button", { name: "Cancel" }));
    await t.page.getByRole("button", { name: /^Arkiv:/ }).waitFor();
    await t.until(async () => (await t.rpc("app_settings")).language === "nb", "bokmål igjen");
  });

  it("menyknappen ytterst til høyre åpner samme meny som filnavnet, inntil høyre kant", async () => {
    const button = t.page.getByRole("button", { name: "Meny", exact: true });
    await t.press(button);
    const items = t.page.getByRole("menu", { name: "Arkiv" });
    await items.getByRole("menuitem", { name: "Lagre", exact: true }).waitFor();
    const [menuBox, buttonBox] = [await items.boundingBox(), await button.boundingBox()];
    assert.ok(menuBox.x + menuBox.width > buttonBox.x, "menyen står under knappen til høyre");
    await t.page.keyboard.press("Escape");
    await items.waitFor({ state: "detached" });
    assert.equal(
      await t.page.evaluate(() => document.activeElement?.getAttribute("aria-label")),
      "Meny",
    );
  });

  it("grupperer arkivmenyen, viser hurtigtaster og skiller nylige filer", async () => {
    await t.type("a = 1");
    await t.rpc("test_set_dialog_path", { name: "oppg1.skcas" });
    await menu("Lagre");
    await t.until(async () => (await t.page.title()) === "oppg1 – SkoleCAS", "lagringen");
    await t.press(t.page.getByRole("button", { name: /^Arkiv:/ }));
    const items = t.page.getByRole("menu", { name: "Arkiv" });
    assert.ok((await items.getByRole("separator").count()) >= 3); // «Egne verktøy» er koblet ut (CUSTOM_TOOLS_ENABLED)
    await items
      .getByRole("group", { name: "Nylige filer" })
      .getByRole("menuitem", { name: "Åpne «oppg1»" })
      .waitFor();
    const save = items.getByRole("menuitem", { name: "Lagre", exact: true });
    assert.match(await save.getAttribute("aria-keyshortcuts"), /^(Meta|Control)\+S$/);
    assert.match(await save.innerText(), /S$/);
    // «Eksporter animasjon» står sammen med den andre eksporten.
    const names = await items.getByRole("menuitem").allInnerTexts();
    const at = (start) => names.findIndex((n) => n.startsWith(start));
    assert.equal(at("Eksporter animasjon"), at("Eksporter …") + 1);
    await t.page.keyboard.press("Escape");
  });

  it("holder arkivmenyen innenfor vinduet ved 200 %", async () => {
    await menu("Innstillinger …");
    const box = t.page.getByRole("dialog", { name: "Innstillinger" });
    await box.getByRole("tab", { name: "Lesing og syn" }).click();
    await box.getByRole("combobox", { name: "Skriftstørrelse" }).selectOption("28");
    await t.press(box.getByRole("button", { name: "Bruk", exact: true }));
    await box.waitFor({ state: "detached" });
    await t.until(
      () => t.page.evaluate(() => Math.abs(Number(document.documentElement.style.zoom) - 2) < 1e-6),
      "200 %",
    );
    await t.press(t.page.getByRole("button", { name: /^Arkiv:/ }));
    const found = await t.page.getByRole("menu", { name: "Arkiv" }).boundingBox();
    assert.ok(found.y >= 0 && found.y + found.height <= 900, JSON.stringify(found));
    // Det nederste valget kan rulles fram og treffes.
    await t.press(t.page.getByRole("menuitem", { name: "Innstillinger …", exact: true }));
    await box.waitFor();
  });

  it("har en ren tom tilstand i tabellen med vei til inntastingen", async () => {
    await t.show("Verditabell");
    // Tabellen nås fra en funksjon; angres den, står den tomme tilstanden igjen.
    await t.page.keyboard.press("Control+z");
    await t.page.getByText("Skriv inn en funksjon i CAS først.").waitFor();
    assert.equal(await t.page.getByRole("table").count(), 0);
    assert.equal(await t.page.getByRole("textbox", { name: "Start" }).count(), 0);
    await t.press(t.page.getByRole("button", { name: "Skriv en funksjon" }));
    await t.until(
      () => input().evaluate((e) => e === document.activeElement),
      "fokus i CAS-inntastingen",
    );
  });

  describe("justerbar panelbredde", () => {
    const splitter = () => t.page.getByRole("separator", { name: "Bredden på panelet" });
    const now = async () => Number(await splitter().getAttribute("aria-valuenow"));
    // CAS-panelet er standard (580 piksler); Utforsk i Graf var 440.
    const panelWidth = () =>
      t.page.locator(".panel-cas").evaluate((e) => Math.round(e.getBoundingClientRect().width));

    it("har standardbredde og kan flyttes med tastatur, dra og dobbeltklikk", async () => {
      await size(1440, 900);
      await splitter().waitFor();
      assert.equal(await now(), 580);
      assert.equal(await panelWidth(), 580);
      await splitter().focus();
      await t.page.keyboard.press("ArrowRight");
      assert.equal(await now(), 600);
      assert.equal(await panelWidth(), 600);
      await t.page.keyboard.press("Shift+ArrowLeft");
      assert.equal(await now(), 520);
      await t.page.keyboard.press("Home");
      assert.equal(await now(), 280);
      await t.page.keyboard.press("End");
      assert.ok((await now()) <= 1440 - 24 - 12 - 320, "grafikken beholder plass");
      await t.page.keyboard.press("Enter");
      assert.equal(await now(), 580);
      // Dra med musen.
      const box = await splitter().boundingBox();
      await t.page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      await t.page.mouse.down();
      await t.page.mouse.move(box.x + box.width / 2 + 100, box.y + box.height / 2, { steps: 4 });
      await t.page.mouse.up();
      assert.equal(await now(), 680);
      await splitter().dblclick();
      assert.equal(await now(), 580);
    });

    it("følger dokumentet, og et nytt dokument får standardbredden", async () => {
      await size(1440, 900);
      await splitter().focus();
      await t.page.keyboard.press("ArrowRight");
      await t.page.keyboard.press("ArrowRight");
      assert.equal(await now(), 620);
      await t.until(
        async () =>
          (await t.rpc("view_state")).layout?.panels.some((p) => p.id === "cas" && p.size === 620),
        "at bredden er lagret i dokumentet",
      );
      await t.reload();
      await splitter().waitFor();
      assert.equal(await now(), 620);
      await t.rpc("new_document");
      await t.reload();
      await splitter().waitFor();
      assert.equal(await now(), 580, "nytt dokument starter i CAS med standardbredden");
    });

    it("er borte når kortene stables", async () => {
      await size(800, 900);
      assert.equal(await splitter().isVisible(), false);
    });
  });
});
