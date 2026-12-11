// «Visning»: valg som gjelder hele appen og virker med en gang, i en liten flate under toppfeltet.
import { createEffect, createSignal, createUniqueId, For, Show } from "solid-js";
import { setDialog } from "../commands";
import type { PythonFigures } from "../generated/dto";
import { t, type Key } from "../i18n";
import { appSettings, fontSize, saveAppSettings, setFontSize } from "../prefs";
import { fail } from "../state";
import { chooseTheme, theme, THEMES, type Theme } from "../theme";
import { ariaBool } from "../aria";

/** Tekststørrelsen i piksler for Normal, Stor og Størst: 100, 129 og 157 % av grunnstørrelsen (14).
 * Kontrakten tar hele piksler, og alle tre står i listen i Innstillinger. */
export const TEXT_STEPS = [14, 18, 22] as const;

export const nearestTextStep = (size: number) =>
  TEXT_STEPS.reduce((best, step) => (Math.abs(step - size) < Math.abs(best - size) ? step : best));

export function Segment<V extends string | number>(props: {
  label: Key;
  value: V;
  options: [V, string][];
  onChange: (value: V) => void;
  help?: Key;
  weights?: number[];
}) {
  const id = createUniqueId();
  return (
    <div class="felt-gruppe">
      <span class="etikett" id={`${id}-l`}>
        {t(props.label)}
      </span>
      <div
        class="segment"
        role="group"
        aria-labelledby={`${id}-l`}
        aria-describedby={props.help ? `${id}-h` : undefined}
        style={{ display: "flex" }}
      >
        <For each={props.options}>
          {([value, text], index) => (
            <button
              type="button"
              aria-pressed={ariaBool(props.value === value)}
              style={{ flex: `${props.weights?.[index()] ?? 1} 1 0` }}
              onClick={() => props.onChange(value)}
            >
              {text}
            </button>
          )}
        </For>
      </div>
      <Show when={props.help}>
        {(help) => (
          <p class="hjelp" id={`${id}-h`}>
            {t(help())}
          </p>
        )}
      </Show>
    </div>
  );
}

export function Switch(props: {
  label: Key;
  help?: Key;
  checked: boolean;
  onChange: (on: boolean) => void;
  /** Hjelpeteksten under tittelen (Lesemodus) eller ved siden av (Storskjerm). */
  below?: boolean;
}) {
  const id = createUniqueId();
  const toggle = (
    <button
      type="button"
      class="bryter"
      role="switch"
      aria-checked={ariaBool(props.checked)}
      aria-labelledby={`${id}-l`}
      onClick={() => props.onChange(!props.checked)}
    >
      <span class="spor">
        <span class="knott" />
      </span>
      {/* På eller Av står ved siden av, så tilstanden ikke bare vises med farge. */}
      <Show when={!props.below}>
        <span class="tilstand">{props.checked ? t("view.on") : t("view.off")}</span>
      </Show>
    </button>
  );
  return (
    <>
      {props.below ? (
        <div style={{ display: "flex", "flex-direction": "column", gap: "4px" }}>
          <div class="rad-flex" style={{ gap: "8px" }}>
            {toggle}
            <span id={`${id}-l`} style={{ font: "700 17px/1.3 var(--font-tekst)" }}>
              {t(props.label)}
            </span>
            <span
              class="tilstand"
              style={{ font: "400 14px/1 var(--font-mono)", color: "var(--blekk-dempet)" }}
            >
              {props.checked ? t("view.on") : t("view.off")}
            </span>
          </div>
          <p class="hjelp" style={{ "padding-left": "60px" }}>
            {t(props.help!)}
          </p>
        </div>
      ) : (
        <div
          class="bryterrad"
          style={{ "border-top": "1px solid var(--linje)", "padding-top": "12px" }}
        >
          <div class="tekst">
            <span id={`${id}-l`} style={{ font: "700 17px/1.3 var(--font-tekst)" }}>
              {t(props.label)}
            </span>
            <span class="hjelp">{t(props.help!)}</span>
          </div>
          {toggle}
        </div>
      )}
    </>
  );
}

export default function ViewMenu() {
  const [open, setOpen] = createSignal(false);
  let button!: HTMLButtonElement;
  let panel: HTMLDivElement | undefined;
  const titleId = createUniqueId();

  const close = (focusButton = true) => {
    setOpen(false);
    if (focusButton) button.focus();
  };
  const outside = (event: Event) => {
    const target = event.target as Node;
    if (!panel?.contains(target) && !button.contains(target)) close(false);
  };
  const escape = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    // Appens egen Escape (verktøy, tastatur) skal ikke ta den.
    event.preventDefault();
    event.stopPropagation();
    close();
  };

  // Lyttere og fokus følger om flaten er åpen.
  createEffect(open, (isOpen) => {
    if (!isOpen) return;
    document.addEventListener("pointerdown", outside, true);
    document.addEventListener("keydown", escape, true);
    queueMicrotask(() => panel?.querySelector<HTMLElement>("button")?.focus());
    return () => {
      document.removeEventListener("pointerdown", outside, true);
      document.removeEventListener("keydown", escape, true);
    };
  });

  const settings = () => appSettings();
  const choose = (change: Parameters<typeof saveAppSettings>[0]) =>
    void saveAppSettings(change).catch(fail);
  const size = () => nearestTextStep(fontSize());
  const changeSize = (step: number) => {
    setFontSize(step);
    choose({ fontSize: step });
  };

  return (
    <>
      <button
        ref={button}
        type="button"
        class="tekstknapp"
        aria-haspopup="dialog"
        aria-expanded={ariaBool(open())}
        aria-pressed={ariaBool(open())}
        onClick={() => setOpen(!open())}
      >
        <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M3 19 8.5 5h1L15 19M5.2 14h7.6" />
          <path d="M15.5 19l3-8 3 8M16.6 16.3h3.8" />
        </svg>
        <span class="visning-tekst">{t("view.title")}</span>
        <svg class="ik ik-s" viewBox="0 0 24 24" aria-hidden="true">
          <path d="m6 9 6 6 6-6" />
        </svg>
      </button>
      <Show when={open()}>
        <div ref={panel} class="dialog visning" role="dialog" aria-labelledby={titleId}>
          <h2 id={titleId}>{t("view.title")}</h2>
          <Switch
            below
            label="view.dyslexia"
            help="view.dyslexiaHelp"
            checked={settings()?.dyslexia ?? false}
            onChange={(dyslexia) => choose({ dyslexia })}
          />
          <Segment<number>
            label="view.textSize"
            value={size()}
            options={[
              [TEXT_STEPS[0], t("view.size.normal")],
              [TEXT_STEPS[1], t("view.size.large")],
              [TEXT_STEPS[2], t("view.size.largest")],
            ]}
            onChange={changeSize}
          />
          <Segment<Theme>
            label="prefs.theme"
            value={theme()}
            options={THEMES.map((v) => [v, t(`prefs.theme.${v}`)])}
            weights={[1.3, 1, 1]}
            onChange={chooseTheme}
          />
          <Segment<PythonFigures>
            label="view.figures"
            help="view.figuresHelp"
            value={settings()?.pythonFigures ?? "asPython"}
            options={[
              ["asPython", t("view.figures.asPython")],
              ["readable", t("view.figures.readable")],
            ]}
            onChange={(pythonFigures) => choose({ pythonFigures })}
          />
          <Switch
            label="view.largeScreen"
            help="view.largeScreenHelp"
            checked={settings()?.largeScreen ?? false}
            onChange={(largeScreen) => choose({ largeScreen })}
          />
          <button
            type="button"
            class="lenkeknapp"
            onClick={() => {
              close(false);
              setDialog("settings");
            }}
          >
            {t("view.more")}
          </button>
        </div>
      </Show>
    </>
  );
}
