// Toppfeltet: logo, filknapp med dokumentnavn, arbeidsområdene som faner, og angre, gjør om og Visning.
import { createEffect, For, on } from "solid-js";
import { appSettings } from "../prefs";
import { arrowNav } from "../focus";
import { t } from "../i18n";
import { app, APPS, setApp } from "../layout";
import { redo, undo, documentState } from "../state";
import { shortcut, withShortcut } from "../shortcuts";
import { SkipLink } from "./A11yAnnouncer";
import FileMenu from "./FileMenu";
import { Logo } from "./Icon";
import ViewMenu from "./ViewMenu";

export default function Header() {
  /** Skjulte arbeidsområder vises ikke, men det som er framme, forsvinner aldri under brukeren. */
  const tabs = () => {
    const hidden = appSettings()?.hiddenApps ?? [];
    return APPS.filter((id) => !hidden.includes(id) || id === app());
  };
  // Skjuler brukeren arbeidsområdet som er framme, går visningen til første synlige fane.
  createEffect(
    on(
      () => (appSettings()?.hiddenApps ?? []).join(","),
      () => {
        const hidden = appSettings()?.hiddenApps ?? [];
        const first = APPS.find((id) => !hidden.includes(id));
        if (first && hidden.includes(app())) setApp(first);
      },
      { defer: true },
    ),
  );
  return (
    <header>
      <SkipLink />
      <div class="topbar">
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
                  aria-selected={app() === id}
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
            disabled={!documentState().canUndo}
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
            disabled={!documentState().canRedo}
            onClick={redo}
          >
            <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
              <path d="m15 14 5-5-5-5" />
              <path d="M20 9H9a5 5 0 0 0 0 10h3" />
            </svg>
          </button>
          <span class="skille" aria-hidden="true" />
          <ViewMenu />
        </div>
      </div>
    </header>
  );
}
