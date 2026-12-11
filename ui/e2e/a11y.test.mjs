// Universell utforming: tastatur, skjermleser og visning. axe på alle visninger og dialoger står i
// `a11y-axe.test.mjs`; tilstandene og oppsettet er felles (`a11y-scenarios.mjs`).
import assert from "node:assert/strict";
import { before, describe, it } from "node:test";
import { BROWSER } from "./harness.mjs";
import { SCENARIOS, recorded, seed, submit, suite, t } from "./a11y-scenarios.mjs";

suite(() => {
  describe("tastatur, skjermleser og visning", () => {
    before(() => t.emulateMedia({ colorScheme: "light", reducedMotion: null, contrast: null }));
    keyboardTests();
    visualTests();
  });
});

// Tastatur og skjermleser.

const press = async (key) => {
  await t.idle();
  await t.page.keyboard.press(key);
};
/** WebKit på macOS tar bare tekstfelt med Tab; Alt (Option) går innom lenker og knapper også. */
const TAB = BROWSER === "webkit" ? "Alt+Tab" : "Tab";
/** Tab flytter bare fokus; i lange rekker ventes det ikke mellom hvert trykk. */
const tab = () => t.page.keyboard.press(TAB);
/** Det fokuserte elementets navn slik testene trenger det. */
const focused = () =>
  t.page.evaluate(() => {
    const e = document.activeElement;
    return (
      e?.getAttribute("aria-valuetext") ?? e?.getAttribute("aria-label") ?? e?.textContent?.trim()
    );
  });
const focusIs = (pattern, what) => t.until(async () => pattern.test((await focused()) ?? ""), what);
const position = async (name) => (await t.named(name)).text;
const announced = (pattern) =>
  t.until(
    async () => pattern.test(await t.page.locator("[data-announcer]").textContent()),
    `kunngjøringen ${pattern}`,
  );

async function openList() {
  await t.canvas().focus();
  await press("Enter");
  await t.page.locator(".a11y-navigator.open [data-a11y-object]").first().waitFor();
  await t.until(
    () => t.page.evaluate(() => document.activeElement?.hasAttribute("data-a11y-object")),
    "fokus i objektlisten",
  );
}

function keyboardTests() {
  it("har en hopplenke til inntastingen som første stopp", async () => {
    // En side som nettopp er åpnet: harnessen har klikket på CAS, og Tab ville fortsatt derfra.
    await t.reload();
    await press(TAB);
    await focusIs(/^Hopp til inntastingen$/, "hopplenken");
    assert.ok((await t.page.locator(".skip-link").boundingBox()).y >= 0, "synlig med fokus");
    await press("Enter");
    await focusIs(/^CAS-inntasting for rad 1$/, "inntastingsfeltet");
  });

  it("flytter et punkt med tastaturet fra objektlisten, med rutesteg og finsteg", async () => {
    await seed(["A = (1, 2)"]);
    await openList();
    await focusIs(/^Punkt A i \(1, 2\)$/, "punktet i listen");
    await press("Enter");
    await announced(/A er valgt og kan flyttes/);
    await press("ArrowRight");
    await t.until(async () => (await position("A")) === "A = (3, 2)", "ett rutesteg");
    await press("Shift+ArrowUp");
    await t.until(async () => (await position("A")) === "A = (3, 2.2)", "finsteget");
    await focusIs(/^Punkt A i \(3, 2\.2\)$/, "ny beskrivelse");
    await announced(/Punkt A i \(3, 2\.2\)/);
    // Egenskapene nås uten høyreklikk, og fokus kommer tilbake til listen.
    await press("Shift+F10");
    await t.properties().waitFor();
    await press("Escape");
    await t.properties().waitFor({ state: "detached" });
    await focusIs(/^Punkt A/, "fokus tilbake i listen");
    // Escape slipper punktet, neste lukker listen og går tilbake til knappen.
    await press("Escape");
    await press("Escape");
    await t.page.locator(".a11y-navigator:not(.open)").waitFor();
    await focusIs(/^Objektliste$/, "knappen til listen");
  });

  it("justerer en glider med piltaster, Page Up, Home og End", async () => {
    await seed(["a = 1"]);
    await openList();
    const slider = t.page.getByRole("slider", { name: "Glider a" }).last();
    await slider.focus();
    const value = async () => (await t.named("a")).slider;
    const { step, min, max } = await value();
    const becomes = (wanted) =>
      t.until(async () => Math.abs((await value()).value - wanted) < 1e-9, `verdien ${wanted}`);
    await press("ArrowRight");
    await becomes(1 + step);
    await press("PageUp");
    await becomes(1 + 11 * step);
    await press("Home");
    await becomes(min);
    await press("End");
    await becomes(max);
  });

  it("bruker verktøy med objekter fra listen og punkter skrevet med koordinater", async () => {
    await seed(["A = (0, 0)", "B = (2, 1)"]);
    await t.show("Verktøy");
    await t.tool("Linjestykke");
    await openList();
    await focusIs(/^Punkt A/, "første punkt");
    await press("Enter");
    await announced(/Venter på mer.*Punkt A/);
    await press("ArrowDown");
    await press("Enter");
    await t.until(
      async () => (await t.objects()).some((o) => o.kind === "segment"),
      "linjestykket",
    );
    await announced(/Laget: Linjestykke .* fra A til B/);

    await t.tool("Punkt");
    await openList();
    const list = t.page.locator(".a11y-navigator");
    await list.getByRole("textbox", { name: "x" }).fill("-3");
    await list.getByRole("textbox", { name: "y" }).fill("1.5");
    await press("Enter");
    await t.until(
      async () => (await t.objects()).some((o) => o.text.endsWith("= (-3, 1.5)")),
      "punktet fra koordinatene",
    );
  });

  it("flytter punkter i 3D fra objektlisten, også i høyden", async () => {
    await seed(["P = (1, 1, 0)"], "space");
    await t.app("3D");
    await t.page.locator(".space[data-quality]").waitFor();
    await t.page.locator(".space canvas").focus();
    await press("Enter");
    await focusIs(/^Punkt P i \(1, 1, 0\)$/, "punktet");
    await press("Enter");
    await press("PageUp");
    await t.until(async () => /^P = \(1, 1, [1-9]/.test(await position("P")), "løftet");
    await press("ArrowLeft");
    await t.until(async () => !/^P = \(1, /.test(await position("P")), "flyttet");
  });

  it("holder fokus i dialoger og gir det tilbake", async () => {
    const file = t.page.getByRole("button", { name: /^Arkiv:/ });
    await file.focus();
    await press("Enter");
    const item = t.page.getByRole("menuitem", { name: "Innstillinger …" });
    await item.waitFor();
    await item.focus();
    await press("Enter");
    await t.dialog("Innstillinger").waitFor();
    await t.idle();
    for (let i = 0; i < 25; i++) {
      await tab();
      assert.ok(
        await t.page.evaluate(() => {
          const e = document.activeElement;
          return e === document.body || e.closest("dialog") !== null;
        }),
        "fokus slapp ut av dialogen",
      );
    }
    await press("Escape");
    await t.dialog("Innstillinger").waitFor({ state: "detached" });
    await focusIs(/^Arkiv:/, "fokus tilbake");
  });

  for (const app of ["2D", "Sannsynlighet", "Kalkulator", "3D"]) {
    it(`har synlig fokus og ingen tastaturfeller i ${app}`, async () => {
      await seed(["f(x) = x^2", "A = (1, 1)", "a = 2"]);
      await t.app(app);
      await t.page.evaluate(() => document.activeElement?.blur());
      await t.page.mouse.click(1279, 799);
      await t.page.evaluate(() => document.activeElement?.blur());
      const seen = new Set();
      let wrapped = false;
      await t.idle();
      for (let i = 0; i < 250 && !wrapped; i++) {
        await tab();
        const found = await t.page.evaluate(() => {
          const e = document.activeElement;
          if (!e || e === document.body) return null;
          e.dataset.visited ??= String(Math.random());
          // Fokuset kan vises på elementet selv eller på merkingen det styrer (regnearket).
          const shown = (n) => {
            const s = getComputedStyle(n);
            return (
              (s.outlineStyle !== "none" && parseFloat(s.outlineWidth) >= 2) ||
              n.matches(".sheet-editor, .splitter") ||
              (n.matches(".inntasting input") &&
                parseFloat(getComputedStyle(n.parentElement).outlineWidth) >= 2)
            );
          };
          const box = e.getBoundingClientRect();
          return {
            id: e.dataset.visited,
            ok: shown(e) && box.width > 1 && box.height > 1,
            html: e.outerHTML.slice(0, 120),
          };
        });
        if (!found) continue;
        assert.ok(found.ok, `usynlig fokus: ${found.html}`);
        wrapped = seen.has(found.id) && seen.size > 5;
        seen.add(found.id);
      }
      assert.ok(wrapped, `Tab kom ikke rundt etter ${seen.size} elementer`);
    });
  }

  it("gir formler og rader en opplest etikett fra motoren", async () => {
    await t.type("f(x) = x^2 - 1/2");
    await t.page
      .getByRole("math", { name: /f av x er lik x i andre minus brøk: teller 1, nevner 2/ })
      .first()
      .waitFor();
    assert.ok((await t.page.locator(".cas-row math").count()) > 0, "MathML finnes");
    // Med etiketten skjules MathML-en, så formelen ikke leses to ganger.
    await t.until(async () => {
      const labelled = t.page.locator('.cas-row .math[role="math"]');
      const hidden = await labelled.locator('math[aria-hidden="true"]').count();
      const shown = await labelled.locator('math:not([aria-hidden="true"])').count();
      return hidden > 0 && shown === 0;
    }, "MathML under en etikett er aria-hidden");
    // CAS leser opp raden med svaret («Rad 1: …»), ikke «Lagt til» som Utforsk.
    await announced(/Rad 1: f av x er lik/);
    const description = t.page.locator("#graphics-description");
    await t.until(
      async () => /Grafikkfeltet viser x fra .* 1 objekt/.test(await description.textContent()),
      "oppsummeringen",
    );
    // Rad 1 er funksjonen; regnestykket står på rad 2.
    const field = t.page.getByRole("combobox", { name: "CAS-inntasting for rad 2" });
    await field.fill("sqrt(8)");
    await submit(field);
    await announced(/Rad 2: 2 ganger kvadratroten av 2|Rad 2: 2 kvadratroten av 2/);
  });
}

// Visning.

/** Kontrasten mellom to farger slik nettleseren gir dem (`tokens` normaliserer til `rgb(...)`). */
function contrast(a, b) {
  const luminance = (color) => {
    const numbers = color.match(/-?[\d.]+/g)?.map(Number);
    assert.ok(numbers && numbers.length >= 3, `ukjent farge: ${color}`);
    const scale = color.startsWith("color(") ? 1 : 255;
    const [r, g, bl] = numbers.slice(0, 3).map((v) => {
      const c = v / scale;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * bl;
  };
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (high + 0.05) / (low + 0.05);
}

const tokens = (names) =>
  t.page.evaluate((names) => {
    const css = getComputedStyle(document.documentElement);
    // Stilarket kan skrive fargen kort (`#fff`, minifisert) eller som uttrykk; nettleseren løser den opp.
    const probe = document.body.appendChild(document.createElement("span"));
    const resolved = Object.fromEntries(
      names.map((n) => {
        probe.style.color = "";
        probe.style.color = css.getPropertyValue(`--${n}`).trim();
        return [n, getComputedStyle(probe).color];
      }),
    );
    probe.remove();
    return resolved;
  }, names);

function visualTests() {
  for (const theme of ["light", "dark"]) {
    for (const more of [false, true]) {
      it(`har nok kontrast på objektfarger og fokusring (${theme}${more ? ", høy kontrast" : ""})`, async () => {
        await t.emulateMedia({ colorScheme: theme, contrast: more ? "more" : "no-preference" });
        const objects = [1, 2, 3, 4, 5, 6].map((n) => `obj-${n}`);
        const other = ["ink", "muted", "axis", "axis-label", "geo-ink", "geo-dependent", "focus"];
        const found = await tokens([
          ...objects,
          ...other,
          "surface",
          "panel",
          "accent-soft",
          "bar",
        ]);
        // Objektfargene bærer også etiketter, så de skal holde kravet til tekst.
        for (const name of [...objects, "ink", "muted", "axis-label", "geo-ink", "geo-dependent"]) {
          for (const back of ["surface", "panel"]) {
            const ratio = contrast(found[name], found[back]);
            assert.ok(ratio >= (more ? 7 : 4.5), `${name} mot ${back}: ${ratio.toFixed(2)}`);
          }
        }
        // Aksene og aksenavnene i 3D tegnes i --axis (blekk, A42); stilarket lastes sammen med 3D-visningen.
        await t.app("3D");
        await t.page.locator(".space canvas").waitFor();
        for (const [name, value] of Object.entries(await tokens(["axis"]))) {
          const ratio = contrast(value, found.surface);
          assert.ok(ratio >= 4.5, `${name}: ${ratio.toFixed(2)}`);
        }
        for (const back of ["surface", "panel", "accent-soft"]) {
          const ratio = contrast(found.focus, found[back]);
          assert.ok(ratio >= 3, `fokusringen mot ${back}: ${ratio.toFixed(2)}`);
        }
        assert.ok(contrast(found.focus, found.bar) >= 3, "fokusringen i topplinjen");
        await t.emulateMedia({ colorScheme: "light", contrast: "no-preference" });
      });
    }
  }

  it("består axe også med høy kontrast", async () => {
    for (const theme of ["light", "dark"]) {
      await t.emulateMedia({ colorScheme: theme, contrast: "more" });
      await SCENARIOS["CAS med figur"](`${theme} høy kontrast: CAS med figur`);
      await t.reset();
    }
    await t.emulateMedia({ colorScheme: "light", contrast: "no-preference" });
  });

  it("har trykkflater på minst 24 × 24 piksler", async () => {
    const small = () =>
      t.page.evaluate(() => {
        const found = [];
        const all = document.querySelectorAll(
          'button, a[href], select, input, summary, [role="slider"], [role="separator"][tabindex]',
        );
        for (let e of all) {
          // Delelinjen (12 px) står alene i mellomrommet mellom panelene, så WCAG 2.5.8 sitt unntak for avstand gjelder.
          if (e.matches(".sheet-editor, .skip-link, .panel-splitter")) continue;
          if (e.matches('input[type="checkbox"], input[type="radio"]')) e = e.closest("label") ?? e;
          const box = e.getBoundingClientRect();
          // Skjulte og visuelt skjulte elementer har ingen trykkflate.
          if (box.width <= 1 || box.height <= 1) continue;
          if (getComputedStyle(e).visibility === "hidden") continue;
          if (box.width < 23.5 || box.height < 23.5) {
            found.push(
              `${e.outerHTML.slice(0, 90)} ${box.width.toFixed(0)}×${box.height.toFixed(0)}`,
            );
          }
        }
        return found;
      });
    const wrong = [];
    for (const name of [
      "CAS med figur",
      "Verktøy",
      "3D",
      "CAS",
      "Sannsynlighet",
      "Kalkulator",
      "Regneark",
      "Verditabell",
      "Dialog innstillinger",
      "Dialog egenskaper",
    ]) {
      await t.reset();
      const keep = recorded.sizes;
      await SCENARIOS[name](`mål: ${name}`);
      recorded.sizes = keep;
      wrong.push(...(await small()).map((s) => `${name}: ${s}`));
    }
    assert.deepEqual(wrong, []);
  });

  for (const [width, height] of [
    [640, 400],
    [320, 640],
  ]) {
    it(`taper ikke innhold ved ${width} × ${height} (forstørret visning)`, async () => {
      await t.page.setViewportSize({ width, height });
      await seed(["f(x) = x^2 - 3", "A = (1, 2)"]);
      for (const name of ["2D", "Sannsynlighet", "Kalkulator", "3D"]) {
        await t.app(name);
        const over = await t.page.evaluate(
          () => document.scrollingElement.scrollWidth - window.innerWidth,
        );
        assert.ok(over <= 1, `${name}: ${over} px vannrett rulling`);
        const panels = t.page.locator(".workspace > .panel");
        for (let i = 0; i < (await panels.count()); i++) {
          await panels.nth(i).scrollIntoViewIfNeeded();
          const box = await panels.nth(i).boundingBox();
          assert.ok(
            box.height >= 300 && box.x >= -1 && box.x + box.width <= width + 1,
            `${name}: panel ${i}`,
          );
        }
      }
      await t.menu("Innstillinger …");
      const box = await t.dialog("Innstillinger").boundingBox();
      assert.ok(
        box.x >= 0 && box.x + box.width <= width && box.height <= height,
        "dialogen får plass",
      );
    });
  }

  it("skiller objekter med mønster som standard, og kan slås av", async () => {
    // Fargeprikken med form sto i Utforsk, som er borte (CAS-raden har ingen formprikk). Valget
    // står igjen og styrer mønstrene i grafikken (`patterned`): på som standard, og husket avslått.
    // Det synlige i grafikken sjekkes ikke her: motoren gir alt funksjon nr. 2 stiplet strek, og
    // punkter har ikke palettfarge, så valget endrer sjelden tegningen (meldt til orkestratoren).
    const choice = async () => {
      await t.menu("Innstillinger …");
      const box = t.dialog("Innstillinger");
      await box.getByRole("tab", { name: "Lesing og syn" }).click();
      return {
        box,
        toggle: box.getByRole("switch", { name: "Skill objekter med mønster og form" }),
      };
    };
    let { box, toggle } = await choice();
    assert.equal(await toggle.getAttribute("aria-checked"), "true");
    await toggle.click();
    await box.getByRole("button", { name: "Bruk", exact: true }).click();
    await t.closed(box);
    await t.reload();
    ({ box, toggle } = await choice());
    assert.equal(await toggle.getAttribute("aria-checked"), "false");
    await box.getByRole("button", { name: "Avbryt", exact: true }).click();
    await t.closed(box);
  });

  it("gir to funksjoner og to punkter ulike merker ved øyet, og ingen med valget av", async () => {
    const badges = () =>
      t.page
        .locator(".cas-row .pattern-badge")
        .evaluateAll((all) => all.map((b) => `${b.dataset.patternDash}|${b.dataset.patternShape}`));
    await t.type("f(x) = x");
    await t.type("g(x) = x + 1");
    await t.type("A = (1, 2)");
    await t.type("B = (3, 4)");
    await t.idle();
    const on = await badges();
    assert.equal(on.length, 4, `merke på hver rad: ${on}`);
    assert.notEqual(on[0], on[1], "funksjonene har ulik strek");
    assert.notEqual(on[2], on[3], "punktene har ulikt merke");
    // Valget av: ingen merker ved radene, og tegningen er som før.
    await t.menu("Innstillinger …");
    const box = t.dialog("Innstillinger");
    await box.getByRole("tab", { name: "Lesing og syn" }).click();
    await box.getByRole("switch", { name: "Skill objekter med mønster og form" }).click();
    await box.getByRole("button", { name: "Bruk", exact: true }).click();
    await t.closed(box);
    await t.idle();
    assert.deepEqual(await badges(), []);
  });

  it("animerer i rolige hopp når mindre bevegelse er ønsket", async () => {
    await t.emulateMedia({ reducedMotion: "reduce" });
    // Glideren står i CAS-raden som eier a; et objekt laget uten rad har ingen glider å vise.
    await t.type("a = 1");
    const values = [];
    await t.idle();
    await t.page.getByRole("button", { name: "Start animasjon av a" }).click();
    // Her måles det over tid. På en travel maskin varer målingen lenger, så grensen følger den:
    // ett hopp i sekundet, utgangsverdien og ett for hvor målingen begynte.
    const started = Date.now();
    while (Date.now() - started < 1600) {
      values.push((await t.named("a")).slider.value);
      await new Promise((done) => setTimeout(done, 50));
    }
    const allowed = Math.floor((Date.now() - started) / 1000) + 2;
    await t.page.getByRole("button", { name: "Stopp animasjon av a" }).click();
    assert.ok(
      new Set(values).size <= allowed,
      `${new Set(values).size} verdier, ventet ≤ ${allowed}`,
    );
    await t.emulateMedia({ reducedMotion: "no-preference" });
  });
}
