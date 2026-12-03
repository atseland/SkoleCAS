import { For, Show } from "solid-js";
import { arrowNav } from "../focus";
// --- help ---
import { openHelp } from "../help";
import { language, LANGUAGES, setLanguage, t, type Language } from "../i18n";
import {
  app,
  APPS,
  panels,
  PANELS,
  perspective,
  resetLayout,
  setApp,
  setPerspective,
  togglePanel,
} from "../layout";
import { documentState } from "../state";
import { nextTheme, theme } from "../theme";
import { SkipLink } from "./A11yAnnouncer";
import FileMenu from "./FileMenu";
// --- dynamics ---
import PerspectiveMenu from "./PerspectiveMenu";
import Icon, { Logo } from "./Icon";

export default function Header() {
  const themeLabel = () => t("header.theme", { theme: t(`theme.${theme()}`) });
  return (
    <header>
      {/* --- a11y --- */}
      <SkipLink />
      <div class="topbar">
        <h1>
          <Logo />
          SkoleCAS
        </h1>
        <FileMenu />
        <nav class="apps" aria-label={t("app.switcher")} onKeyDown={arrowNav}>
          <For each={APPS}>
            {(id) => (
              <button type="button" aria-current={app() === id} onClick={() => setApp(id)}>
                {t(`app.${id}`)}
              </button>
            )}
          </For>
        </nav>
        <span class="document">
          {documentState().name ?? t("document.untitled")}
          <Show when={documentState().dirty}>
            <span title={t("document.unsaved")}>
              {" "}
              •<span class="visually-hidden">{t("document.unsaved")}</span>
            </span>
          </Show>
        </span>
        <button
          type="button"
          class="with-icon"
          aria-pressed={perspective()}
          onClick={() => setPerspective(!perspective())}
        >
          <Icon name="layout" />
          {t("header.perspectives")}
        </button>
        {/* --- help --- */}
        <button
          type="button"
          class="icon-button help-button"
          aria-label={t("help.button")}
          title={`${t("help.button")} (F1)`}
          onClick={() => void openHelp()}
        >
          <span aria-hidden="true">?</span>
        </button>
        {/* --- /help --- */}
        <select
          aria-label={t("header.language")}
          value={language()}
          onChange={(e) => setLanguage(e.currentTarget.value as Language)}
        >
          <For each={LANGUAGES}>
            {(l) => (
              <option value={l.id} selected={l.id === language()}>
                {l.name}
              </option>
            )}
          </For>
        </select>
        <button
          type="button"
          class="icon-button"
          aria-label={themeLabel()}
          title={themeLabel()}
          onClick={nextTheme}
        >
          <Icon name="theme" />
        </button>
      </div>
      <Show when={perspective()}>
        <fieldset class="perspectives">
          <legend class="visually-hidden">{t("header.panels")}</legend>
          <For each={PANELS}>
            {(panel) => (
              <label>
                <input
                  type="checkbox"
                  checked={panels().includes(panel)}
                  onChange={() => togglePanel(panel)}
                />
                {t(`panel.${panel}`)}
              </label>
            )}
          </For>
          <button type="button" onClick={resetLayout}>
            {t("header.reset")}
          </button>
          {/* --- dynamics --- */}
          <PerspectiveMenu />
        </fieldset>
      </Show>
    </header>
  );
}
