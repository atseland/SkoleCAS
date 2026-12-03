// Innstillingsdialogen: appens språk og utseende, og valgene som lagres i dokumentet.
import { createSignal, For, Show } from "solid-js";
import { createStore, unwrap } from "solid-js/store";
import { patterns, setPatterns } from "../a11y";
import type { ViewId } from "../api";
import { language, LANGUAGES, setLanguage, t, type Key, type Language } from "../i18n";
import { applySettings, docSettings, fontSize, saveAppSettings, setFontSize } from "../prefs";
import type { DocSettings, GraphicsSettings } from "../prefsApi";
import { fail } from "../state";
import { chooseTheme, theme, THEMES, type Theme } from "../theme";
import Dialog from "./Dialog";
import SettingsTabs, { type Tab } from "./SettingsTabs";

const FONT_SIZES = [12, 13, 14, 16, 18, 20, 22, 24, 28];

export function Choice<T extends string | number>(props: {
  label: string;
  value: T;
  options: [T, string][];
  onChange: (value: T) => void;
}) {
  return (
    <label class="field-row">
      <span>{props.label}</span>
      <select
        onChange={(e) => {
          const found = props.options.find(([v]) => String(v) === e.currentTarget.value);
          if (found) props.onChange(found[0]);
        }}
      >
        <For each={props.options}>
          {([value, label]) => (
            <option value={String(value)} selected={value === props.value}>
              {label}
            </option>
          )}
        </For>
      </select>
    </label>
  );
}

export function Check(props: { label: string; checked: boolean; onChange: (on: boolean) => void }) {
  return (
    <label class="check-row">
      <input
        type="checkbox"
        checked={props.checked}
        onChange={(e) => props.onChange(e.currentTarget.checked)}
      />
      <span>{props.label}</span>
    </label>
  );
}

export default function SettingsPreferences(props: { onClose: () => void }) {
  const [draft, setDraft] = createStore<DocSettings>(structuredClone(unwrap(docSettings())));
  // --- layout-ux --- Språk og tema virker straks, som i topplinjen. «Avbryt» setter dem tilbake.
  const opened = { language: language(), theme: theme() };
  function cancel() {
    if (language() !== opened.language) setLanguage(opened.language);
    if (theme() !== opened.theme) chooseTheme(opened.theme);
    props.onClose();
  }
  // --- a11y ---
  const [chosenPatterns, setChosenPatterns] = createSignal(patterns());
  const [chosenFont, setChosenFont] = createSignal(fontSize());
  const [view, setView] = createSignal<ViewId>("graphics");
  const [saved, setSaved] = createSignal(false);

  const standard = () =>
    draft.rounding.mode === "significantFigures" && draft.rounding.digits === 10;
  const [rounding, setRounding] = createSignal(standard() ? "standard" : draft.rounding.mode);

  const graphics = () => draft[view()];
  const set = <K extends keyof GraphicsSettings>(key: K, value: GraphicsSettings[K]) =>
    setDraft(view(), key as "ratio", value as number);

  const result = (): DocSettings => {
    const next = structuredClone(unwrap(draft));
    if (rounding() === "standard") next.rounding = { mode: "significantFigures", digits: 10 };
    return next;
  };

  async function apply(event: SubmitEvent) {
    event.preventDefault();
    try {
      const size = chosenFont();
      if (size !== fontSize()) {
        setFontSize(size);
        await saveAppSettings({ fontSize: size });
      }
      await applySettings(result());
      setPatterns(chosenPatterns());
      props.onClose();
    } catch (reason) {
      fail(reason);
    }
  }

  async function keepAsDefault() {
    try {
      await saveAppSettings({ defaults: result() });
      setSaved(true);
    } catch (reason) {
      fail(reason);
    }
  }

  const general = () => (
    <>
      <Choice<Language>
        label={t("prefs.language")}
        value={language()}
        options={LANGUAGES.map((l) => [l.id, l.name])}
        onChange={setLanguage}
      />
      <Choice<Theme>
        label={t("prefs.theme")}
        value={theme()}
        options={THEMES.map((v) => [v, t(`prefs.theme.${v}`)])}
        onChange={chooseTheme}
      />
      <Choice
        label={t("prefs.fontSize")}
        value={chosenFont()}
        options={FONT_SIZES.map((v) => [v, `${v} px`])}
        onChange={setChosenFont}
      />
      {/* --- a11y --- */}
      <Check label={t("a11y.patterns")} checked={chosenPatterns()} onChange={setChosenPatterns} />
      <p class="hint">{t("a11y.patternsHelp")}</p>
    </>
  );

  const calculation = () => (
    <>
      <Choice<string>
        label={t("prefs.rounding")}
        value={rounding()}
        options={["standard", "decimals", "significantFigures"].map((v) => [
          v,
          t(`prefs.rounding.${v}` as Key),
        ])}
        onChange={(v) => {
          setRounding(v);
          if (v === "decimals") setDraft("rounding", { mode: v, digits: 2 });
          if (v === "significantFigures") setDraft("rounding", { mode: v, digits: 3 });
        }}
      />
      <Show when={rounding() !== "standard"}>
        <label class="field-row">
          <span>{t("prefs.digits")}</span>
          <input
            type="number"
            min={rounding() === "decimals" ? 0 : 1}
            max="15"
            step="1"
            required
            value={draft.rounding.digits}
            onInput={(e) => {
              const value = e.currentTarget.valueAsNumber;
              if (Number.isInteger(value)) setDraft("rounding", "digits", value);
            }}
          />
        </label>
      </Show>
      <Choice
        label={t("prefs.angle")}
        value={draft.angleUnit}
        options={(["standard", "degrees", "radians"] as const).map((v) => [
          v,
          t(`prefs.angle.${v}`),
        ])}
        onChange={(v) => setDraft("angleUnit", v)}
      />
      <p class="hint">{t("prefs.angle.note")}</p>
      <Choice
        label={t("prefs.labeling")}
        value={draft.labeling}
        options={(["automatic", "pointsOnly", "off"] as const).map((v) => [
          v,
          t(`prefs.labeling.${v}`),
        ])}
        onChange={(v) => setDraft("labeling", v)}
      />
    </>
  );

  const drawing = () => (
    <>
      <Choice<ViewId>
        label={t("prefs.view")}
        value={view()}
        options={[
          ["graphics", t("panel.graphics")],
          ["graphics2", t("panel.graphics2")],
        ]}
        onChange={setView}
      />
      <Check label={t("prefs.axes")} checked={graphics().axesVisible} onChange={(v) => set("axesVisible", v)} />
      <Check
        label={t("prefs.numbers")}
        checked={graphics().numbersVisible}
        onChange={(v) => set("numbersVisible", v)}
      />
      <Choice<string>
        label={t("prefs.grid")}
        value={graphics().gridVisible ? graphics().gridType : "none"}
        options={["none", "major", "majorAndMinor", "polar"].map((v) => [
          v,
          t(`prefs.grid.${v}` as Key),
        ])}
        onChange={(v) => {
          set("gridVisible", v !== "none");
          if (v !== "none") set("gridType", v as GraphicsSettings["gridType"]);
        }}
      />
      <For each={["xLabel", "yLabel"] as const}>
        {(key) => (
          <label class="field-row">
            <span>{t(`prefs.${key}`)}</span>
            <input type="text" maxLength={40} value={graphics()[key]} onInput={(e) => set(key, e.currentTarget.value)} />
          </label>
        )}
      </For>
      <Check label={t("prefs.lockRatio")} checked={graphics().lockRatio} onChange={(v) => set("lockRatio", v)} />
      <Show when={!graphics().lockRatio}>
        <label class="field-row">
          <span>{t("prefs.ratio")}</span>
          <input
            type="number"
            min="0.01"
            max="100"
            step="any"
            required
            value={graphics().ratio}
            onInput={(e) => {
              const value = e.currentTarget.valueAsNumber;
              if (Number.isFinite(value)) set("ratio", value);
            }}
          />
        </label>
      </Show>
      <Check
        label={t("prefs.ownBackground")}
        checked={graphics().background !== ""}
        onChange={(v) => set("background", v ? "#ffffff" : "")}
      />
      <Show when={graphics().background !== ""}>
        <label class="field-row">
          <span>{t("prefs.background")}</span>
          <input type="color" value={graphics().background} onInput={(e) => set("background", e.currentTarget.value)} />
        </label>
      </Show>
    </>
  );

  // Fanene lages én gang, så feltet beholder fokus når språket byttes.
  const tab = (id: string, label: Key, content: Tab["content"]): Tab => ({
    id,
    get label() {
      return t(label);
    },
    content,
  });
  const tabs = [
    tab("general", "prefs.tab.general", general),
    tab("calculation", "prefs.tab.calculation", calculation),
    tab("graphics", "prefs.tab.graphics", drawing),
  ];

  return (
    <Dialog title={t("prefs.title")} onCancel={cancel}>
      <form class="wide-form" onSubmit={apply}>
        <SettingsTabs label={t("prefs.title")} tabs={tabs} />
        <Show when={saved()}>
          <p class="hint" role="status">
            {t("prefs.defaultSaved")}
          </p>
        </Show>
        <div class="actions">
          <button type="button" class="leading" onClick={() => void keepAsDefault()}>
            {t("prefs.saveDefault")}
          </button>
          <button type="button" onClick={cancel}>
            {t("common.cancel")}
          </button>
          <button type="submit" class="primary">
            {t("common.ok")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
