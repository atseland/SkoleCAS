// Toppfeltet: logo, filknapp med dokumentnavn, arbeidsområdene som faner, og angre, gjør om og Visning.
import { createEffect, For, onSettled } from "solid-js";
import { answersOpen, setAnswersOpen } from "../choices";
import { appSettings, fontSize } from "../prefs";
import { arrowNav } from "../focus";
import { t } from "../i18n";
import { app, APPS, setApp, surfaceReady } from "../layout";
import { redo, undo, documentState } from "../state";
import { shortcut, withShortcut } from "../shortcuts";
import { SkipLink } from "./A11yAnnouncer";
import FileMenu, { MenuButton } from "./FileMenu";
import { Logo } from "./Icon";
import ViewMenu from "./ViewMenu";
import { ariaBool } from "../aria";

export default function Header() {
  /** Skjulte arbeidsområder vises ikke, men det som er framme, forsvinner aldri under brukeren. */
  const tabs = () => {
    const hidden = appSettings()?.hiddenApps ?? [];
    return APPS.filter((id) => !hidden.includes(id) || id === app());
  };
  // Skjuler brukeren arbeidsområdet som er framme, går visningen til første synlige fane.
  createEffect(
    (): string[] => appSettings()?.hiddenApps ?? [],
    (hidden) => {
      const first = APPS.find((id) => !hidden.includes(id));
      if (first && hidden.includes(app())) setApp(first);
    },
    { defer: true },
  );
  // Toppfeltet velger form etter om innholdet faktisk får plass, ikke etter faste bruddpunkter: normal,
  // så kompakt, så brutt (to linjer). Det gir samme resultat med CSS-zoom og webview-zoom (Storskjerm,
  // Stor tekst), der vindusbredden i px ikke sier hvor mye plass det er.
  let bar!: HTMLDivElement;
  let lastWidth = -1;
  // Fanene krymper ikke, så for lite plass viser seg som at fanelisten (eller toppfeltet) renner over.
  const fits = () => {
    const tabs = bar.querySelector<HTMLElement>('[role="tablist"]');
    return (
      bar.scrollWidth <= bar.clientWidth + 1 && (!tabs || tabs.scrollWidth <= tabs.clientWidth + 1)
    );
  };
  function fit() {
    for (const mode of ["normal", "kompakt"]) {
      bar.dataset.topbar = mode;
      if (fits()) return;
    }
    bar.dataset.topbar = "brutt";
  }
  let frame = 0;
  const refit = () => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(fit);
  };
  onSettled(() => {
    const watch = new ResizeObserver(() => {
      // Bare breddeendringer; høyden endres av at toppfeltet selv bytter form.
      if (bar.clientWidth === lastWidth) return;
      lastWidth = bar.clientWidth;
      refit();
    });
    watch.observe(bar);
    return () => {
      watch.disconnect();
      cancelAnimationFrame(frame);
    };
  });
  // Innholdet som kan gjøre fanene og knappene bredere: språk, valgte faner, dokumentnavn og størrelse.
  createEffect(
    () => [
      t("app.cas"),
      tabs().length,
      documentState().name,
      fontSize(),
      appSettings()?.largeScreen,
    ],
    // `bar` er satt: ref-en kjøres når JSX-en lages, før effekten.
    () => {
      refit();
    },
  );
  return (
    <header>
      <SkipLink />
      <div class="topbar" ref={bar} data-topbar="normal">
        <div class="topbar-left">
          <h1 class="merke">
            <Logo />
            SkoleCAS
          </h1>
          <FileMenu />
        </div>
        <nav class="apps" aria-label={t("app.nav")}>
          <div role="tablist" aria-label={t("app.switcher")} onKeyDown={arrowNav}>
            <For each={tabs()}>
              {(id) => (
                <button
                  type="button"
                  class="fane hovedfane"
                  role="tab"
                  aria-selected={ariaBool(app() === id)}
                  onClick={() => setApp(id)}
                >
                  {t(`app.${id}`)}
                </button>
              )}
            </For>
          </div>
        </nav>
        <div class="topbar-actions">
          <button
            type="button"
            class="ikonknapp"
            aria-label={t("graphics.undo")}
            title={withShortcut(t("graphics.undo"), "undo")}
            aria-keyshortcuts={shortcut("undo").keys}
            disabled={!surfaceReady() || !documentState().canUndo}
            onClick={undo}
          >
            <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M9 14 4 9l5-5" />
              <path d="M4 9h11a5 5 0 0 1 0 10h-3" />
            </svg>
          </button>
          <button
            type="button"
            class="ikonknapp"
            aria-label={t("graphics.redo")}
            title={withShortcut(t("graphics.redo"), "redo")}
            aria-keyshortcuts={shortcut("redo").keys}
            disabled={!surfaceReady() || !documentState().canRedo}
            onClick={redo}
          >
            <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
              <path d="m15 14 5-5-5-5" />
              <path d="M20 9H9a5 5 0 0 0 0 10h3" />
            </svg>
          </button>
          <span class="skille" aria-hidden="true" />
          <button
            type="button"
            class="answer-toggle-panel"
            aria-pressed={ariaBool(answersOpen())}
            title={t("answers.toggleHint")}
            onClick={() => setAnswersOpen(!answersOpen())}
          >
            {t("answers.title")}
          </button>
          <ViewMenu />
          <MenuButton />
        </div>
      </div>
    </header>
  );
}
