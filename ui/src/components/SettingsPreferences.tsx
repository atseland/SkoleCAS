// Innstillingsdialogen: navigasjon til venstre (Generelt, Regning, Grafikk, Python, Lesing og syn),
// innhold til høyre. Språk og fargetema virker straks, som i toppfeltet, og «Avbryt» setter dem tilbake.
// Resten gjelder først når brukeren trykker «Bruk».
import { createSignal, createUniqueId, For, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import { createStore, snapshot } from "solid-js";
import { patterns, setPatterns } from "../a11y";
import type { ViewId } from "../api";
import { APPS, type AppId } from "../layout";
import type { PythonFigures, PythonSettings } from "../generated/dto";
import { language, LANGUAGES, setLanguage, t, type Key, type Language } from "../i18n";
import {
  appSettings,
  applySettings,
  docSettings,
  fontSize,
  saveAppSettings,
  setFontSize,
} from "../prefs";
import type { DocSettings, GraphicsSettings } from "../prefsApi";
import { arrowNav } from "../focus";
import { fail } from "../state";
import { chooseTheme, theme, THEMES, type Theme } from "../theme";
import DecimalInput from "./DecimalInput";
import Dialog from "./Dialog";
import { nearestTextStep, Segment, Switch, TEXT_STEPS } from "./ViewMenu";
import { ariaBool } from "../aria";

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
      <span class="velg">
        <select
          class="felt tekst"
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
        <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
          <path d="m6 9 6 6 6-6" />
        </svg>
      </span>
    </label>
  );
}

export function Check(props: {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <label class="avkryss check-row">
      <input
        type="checkbox"
        checked={props.checked}
        aria-disabled={ariaBool(props.disabled)}
        onClick={(e) => props.disabled && e.preventDefault()}
        onChange={(e) => props.onChange(e.currentTarget.checked)}
      />
      <span>{props.label}</span>
    </label>
  );
}

/** Valg av ett alternativ i en liten gruppe, med radioknapper (lange tekster passer ikke i et segment). */
function Radios<T extends string>(props: {
  legend: string;
  values: T[];
  value: T;
  label: (value: T) => string;
  onChange: (value: T) => void;
}) {
  const name = createUniqueId();
  return (
    <fieldset class="inn-gruppe">
      <legend>{props.legend}</legend>
      <For each={props.values}>
        {(value) => (
          <label class="avkryss">
            <input
              type="radio"
              name={name}
              checked={props.value === value}
              onChange={() => props.onChange(value)}
            />
            {props.label(value)}
          </label>
        )}
      </For>
    </fieldset>
  );
}

type TabId = "general" | "calculation" | "graphics" | "python" | "reading";
const TABS: [TabId, Key][] = [
  ["general", "prefs.tab.general"],
  ["calculation", "prefs.tab.calculation"],
  ["graphics", "prefs.tab.graphics"],
  ["python", "prefs.tab.python"],
  ["reading", "prefs.tab.reading"],
];

/** JSON med sorterte nøkler, så rekkefølgen i objektene ikke teller som en endring. */
const stable = (value: unknown): string =>
  JSON.stringify(value, (_, v) =>
    v && typeof v === "object" && !Array.isArray(v)
      ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => a.localeCompare(b)))
      : v,
  );

export default function SettingsPreferences(props: { onClose: () => void }) {
  const [draft, setDraft] = createStore<DocSettings>(structuredClone(snapshot(docSettings())));
  const opened = { language: language(), theme: theme() };
  function cancel() {
    if (language() !== opened.language) setLanguage(opened.language);
    if (theme() !== opened.theme) chooseTheme(opened.theme);
    props.onClose();
  }
  const prefix = createUniqueId();
  const [tab, setTab] = createSignal<TabId>("general");
  const [chosenPatterns, setChosenPatterns] = createSignal(patterns());
  const [chosenFont, setChosenFont] = createSignal(fontSize());
  const [view, setView] = createSignal<ViewId>("graphics");
  const [asDefault, setAsDefault] = createSignal(false);

  // Valgene som hører til appen og ikke dokumentet.
  const app = appSettings();
  const [hidden, setHidden] = createSignal<string[]>(app?.hiddenApps ?? []);
  const [dyslexia, setDyslexia] = createSignal(app?.dyslexia ?? false);
  const [largeScreen, setLargeScreen] = createSignal(app?.largeScreen ?? false);
  const [figures, setFigures] = createSignal<PythonFigures>(app?.pythonFigures ?? "asPython");
  const [python, setPython] = createStore<Partial<PythonSettings>>({
    wrap: app?.python.wrap,
    liveCheck: app?.python.liveCheck,
    completion: app?.python.completion,
    completionKeywords: app?.python.completionKeywords,
    layout: app?.python.layout,
    verbosity: app?.python.verbosity,
  });

  const standard = () =>
    draft.rounding.mode === "significantFigures" && draft.rounding.digits === 10;
  // oxlint-disable-next-line solid/reactivity -- startvalg fra utkastet; valget i lista styrer etterpå
  const [rounding, setRounding] = createSignal(standard() ? "standard" : draft.rounding.mode);

  const graphics = () => draft[view()];
  const set = <K extends keyof GraphicsSettings>(key: K, value: GraphicsSettings[K]) =>
    setDraft((d) => {
      d[view()][key] = value;
    });

  const result = (): DocSettings => {
    const next = structuredClone(snapshot(draft));
    if (rounding() === "standard") next.rounding = { mode: "significantFigures", digits: 10 };
    return next;
  };

  async function apply(event: SubmitEvent) {
    event.preventDefault();
    try {
      const next = result();
      // Et dokument som ikke er rørt, skal ikke merkes som endret av at innstillingene åpnes og brukes.
      const docChanged = stable(next) !== stable(docSettings());
      const size = chosenFont();
      if (size !== fontSize()) setFontSize(size);
      const current = appSettings();
      await saveAppSettings({
        ...(size !== current?.fontSize && { fontSize: size }),
        hiddenApps: hidden(),
        dyslexia: dyslexia(),
        largeScreen: largeScreen(),
        pythonFigures: figures(),
        // oxlint-disable-next-line typescript/no-non-null-assertion -- lastes ved oppstart, før dialogen kan åpnes
        python: { ...current!.python, ...python },
        ...(asDefault() && { defaults: next }),
      });
      if (docChanged) await applySettings(next);
      setPatterns(chosenPatterns());
      props.onClose();
    } catch (reason) {
      fail(reason);
    }
  }

  const toggleApp = (id: AppId, on: boolean) =>
    setHidden(on ? hidden().filter((h) => h !== id) : [...hidden(), id]);
  /** Minst ett arbeidsområde må være synlig. */
  const shown = () => APPS.filter((id) => !hidden().includes(id));

  const general = () => (
    <>
      <Choice<Language>
        label={t("prefs.language")}
        value={language()}
        options={LANGUAGES.map((l) => [l.id, l.name])}
        onChange={setLanguage}
      />
      <fieldset class="inn-gruppe inn-apper">
        <legend>{t("prefs.apps")}</legend>
        <p class="hjelp">{t("prefs.appsHelp")}</p>
        <div class="inn-apper-rutenett">
          <For each={APPS}>
            {(id) => (
              <Check
                label={t(`app.${id}`)}
                checked={shown().includes(id)}
                disabled={shown().length === 1 && shown()[0] === id}
                onChange={(on) => toggleApp(id, on)}
              />
            )}
          </For>
        </div>
      </fieldset>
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
          if (v === "decimals") setDraft((d) => void (d.rounding = { mode: v, digits: 2 }));
          if (v === "significantFigures")
            setDraft((d) => void (d.rounding = { mode: v, digits: 3 }));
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
              if (Number.isInteger(value)) setDraft((d) => void (d.rounding.digits = value));
            }}
          />
        </label>
      </Show>
      <Choice
        label={t("prefs.answerForm")}
        value={draft.answerForm}
        options={(["exact", "decimal"] as const).map((v) => [v, t(`prefs.answerForm.${v}`)])}
        onChange={(v) => setDraft((d) => void (d.answerForm = v))}
      />
      <Choice
        label={t("prefs.angle")}
        value={draft.angleUnit}
        options={(["standard", "degrees", "radians"] as const).map((v) => [
          v,
          t(`prefs.angle.${v}`),
        ])}
        onChange={(v) => setDraft((d) => void (d.angleUnit = v))}
      />
      <p class="hjelp">{t("prefs.angle.note")}</p>
      <Choice
        label={t("prefs.labeling")}
        value={draft.labeling}
        options={(["automatic", "pointsOnly", "off"] as const).map((v) => [
          v,
          t(`prefs.labeling.${v}`),
        ])}
        onChange={(v) => setDraft((d) => void (d.labeling = v))}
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
      <div class="inn-gruppe">
        <Check
          label={t("prefs.axes")}
          checked={graphics().axesVisible}
          onChange={(v) => set("axesVisible", v)}
        />
        <Check
          label={t("prefs.numbers")}
          checked={graphics().numbersVisible}
          onChange={(v) => set("numbersVisible", v)}
        />
      </div>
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
      <div class="felt-par">
        <For each={["xLabel", "yLabel"] as const}>
          {(key) => (
            <label class="field-row">
              <span>{t(`prefs.${key}`)}</span>
              <input
                type="text"
                maxlength={40}
                placeholder={key === "xLabel" ? "x" : "y"}
                value={graphics()[key]}
                onInput={(e) => set(key, e.currentTarget.value)}
              />
            </label>
          )}
        </For>
      </div>
      <Check
        label={t("prefs.lockRatio")}
        checked={graphics().lockRatio}
        onChange={(v) => set("lockRatio", v)}
      />
      <Show when={!graphics().lockRatio}>
        <label class="field-row">
          <span>{t("prefs.ratio")}</span>
          <DecimalInput value={graphics().ratio} onValue={(value) => set("ratio", value)} />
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
          <input
            type="color"
            value={graphics().background}
            onInput={(e) => set("background", e.currentTarget.value)}
          />
        </label>
      </Show>
    </>
  );

  const pythonTab = () => (
    <>
      <Segment<PythonFigures>
        label="view.figures"
        help="view.figuresHelp"
        value={figures()}
        options={[
          ["asPython", t("view.figures.asPython")],
          ["readable", t("view.figures.readable")],
        ]}
        onChange={setFigures}
      />
      <div class="inn-gruppe">
        <Check
          label={t("python.view.wrap")}
          checked={largeScreen() || !!python.wrap}
          disabled={largeScreen()}
          onChange={(wrap) => setPython((p) => void (p.wrap = wrap))}
        />
        <Check
          label={t("python.view.liveCheck")}
          checked={!!python.liveCheck}
          onChange={(on) => setPython((p) => void (p.liveCheck = on))}
        />
        <p class="hjelp">{t("python.view.liveCheckHelp")}</p>
        <Check
          label={t("python.view.completion")}
          checked={!!python.completion}
          onChange={(on) => setPython((p) => void (p.completion = on))}
        />
        <Check
          label={t("python.view.keywords")}
          checked={!!python.completion && !!python.completionKeywords}
          disabled={!python.completion}
          onChange={(on) => setPython((p) => void (p.completionKeywords = on))}
        />
      </div>
      <Radios<PythonSettings["layout"]>
        legend={t("python.view.layout")}
        values={["auto", "side", "stacked"]}
        value={python.layout ?? "auto"}
        label={(v) => t(`python.view.layout.${v}`)}
        onChange={(v) => setPython((p) => void (p.layout = v))}
      />
      <Radios<PythonSettings["verbosity"]>
        legend={t("python.view.verbosity")}
        values={["all", "summary", "status"]}
        value={python.verbosity ?? "summary"}
        label={(v) => t(`python.view.verbosity.${v}`)}
        onChange={(v) => setPython((p) => void (p.verbosity = v))}
      />
    </>
  );

  const reading = () => (
    <>
      <Segment<Theme>
        label="prefs.theme"
        value={theme()}
        options={THEMES.map((v) => [v, t(`prefs.theme.${v}`)])}
        onChange={chooseTheme}
      />
      <Segment<number>
        label="view.textSize"
        value={nearestTextStep(chosenFont())}
        options={[
          [TEXT_STEPS[0], t("view.size.normal")],
          [TEXT_STEPS[1], t("view.size.large")],
          [TEXT_STEPS[2], t("view.size.largest")],
        ]}
        onChange={setChosenFont}
      />
      <Choice
        label={t("prefs.fontSize")}
        value={chosenFont()}
        options={FONT_SIZES.map((v) => [v, `${v} px`])}
        onChange={setChosenFont}
      />
      <div class="inn-gruppe">
        <Switch
          label="view.dyslexia"
          help="view.dyslexiaHelp"
          checked={dyslexia()}
          onChange={setDyslexia}
        />
        <Switch
          label="view.largeScreen"
          help="view.largeScreenHelp"
          checked={largeScreen()}
          onChange={setLargeScreen}
        />
        <Switch
          label="a11y.patterns"
          help="a11y.patternsHelp"
          checked={chosenPatterns()}
          onChange={setChosenPatterns}
        />
      </div>
    </>
  );

  const content: Record<TabId, () => JSX.Element> = {
    general,
    calculation,
    graphics: drawing,
    python: pythonTab,
    reading,
  };

  return (
    <Dialog
      title={t("prefs.title")}
      size="ramme"
      class="innstillinger"
      closeLabel={t("prefs.close")}
      onCancel={cancel}
    >
      <form onSubmit={(event) => void apply(event).catch(fail)}>
        <div class="inn-kropp">
          <nav aria-label={t("prefs.title")}>
            <div role="tablist" aria-orientation="vertical" onKeyDown={arrowNav}>
              <For each={TABS}>
                {([id, label]) => (
                  <button
                    type="button"
                    class="menyvalg"
                    role="tab"
                    id={`${prefix}-tab-${id}`}
                    aria-selected={ariaBool(tab() === id)}
                    aria-controls={`${prefix}-panel`}
                    tabindex={tab() === id ? 0 : -1}
                    onClick={() => setTab(id)}
                  >
                    {t(label)}
                  </button>
                )}
              </For>
            </div>
          </nav>
          <div
            class="inn-innhold"
            role="tabpanel"
            id={`${prefix}-panel`}
            aria-labelledby={`${prefix}-tab-${tab()}`}
          >
            <For each={[tab()]}>{(id) => content[id]()}</For>
          </div>
        </div>
        <div class="dialogfot">
          <label class="avkryss venstre">
            <input
              type="checkbox"
              checked={asDefault()}
              onChange={(e) => setAsDefault(e.currentTarget.checked)}
            />
            {t("prefs.asDefault")}
          </label>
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
