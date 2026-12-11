// Python-valg: det som bare gjelder Python (plassering, kodehjelp, hva skjermleseren leser). Tekststørrelse,
// fargetema, storskjerm og figurer ligger i Visning-menyen i toppfeltet. Et ikke-modalt panel under knappen;
// Escape eller klikk utenfor lukker det, og fokus går tilbake til knappen.
import { createSignal, createUniqueId, For, onCleanup, onSettled, Show } from "solid-js";
import { t } from "../i18n";
import type { Verbosity } from "../python/announcer";
import { type Layout, settings } from "./pythonSettings";
import { ariaBool } from "../aria";

const LAYOUTS: Layout[] = ["auto", "side", "stacked"];
const VERBOSITIES: Verbosity[] = ["all", "summary", "status"];

function Check(props: {
  label: string;
  help?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  const id = createUniqueId();
  return (
    <div class="python-view-row">
      <input
        type="checkbox"
        id={id}
        checked={props.checked}
        aria-disabled={ariaBool(props.disabled)}
        aria-describedby={props.help ? `${id}-help` : undefined}
        onClick={(e) => {
          if (props.disabled) {
            e.preventDefault();
            return;
          }
          props.onChange(e.currentTarget.checked);
        }}
      />
      <label for={id}>{props.label}</label>
      <Show when={props.help}>
        <span id={`${id}-help`} class="python-view-help">
          {props.help}
        </span>
      </Show>
    </div>
  );
}

function Choice<T extends string>(props: {
  legend: string;
  name: string;
  values: T[];
  value: T;
  label: (v: T) => string;
  onChange: (v: T) => void;
}) {
  return (
    <fieldset class="python-view-set">
      <legend>{props.legend}</legend>
      <For each={props.values}>
        {(value) => {
          const id = createUniqueId();
          return (
            <div class="python-view-row">
              <input
                type="radio"
                id={id}
                name={props.name}
                checked={props.value === value}
                onChange={() => props.onChange(value)}
              />
              <label for={id}>{props.label(value)}</label>
            </div>
          );
        }}
      </For>
    </fieldset>
  );
}

export default function PythonViewMenu() {
  const [open, setOpen] = createSignal(false);
  const panelId = createUniqueId();
  let button!: HTMLButtonElement;
  let panel: HTMLDivElement | undefined;

  const close = (refocus: boolean) => {
    setOpen(false);
    if (refocus) button.focus();
  };
  const outside = (event: PointerEvent) => {
    const target = event.target as Node;
    if (open() && !panel?.contains(target) && !button.contains(target)) close(false);
  };
  onSettled(() => document.addEventListener("pointerdown", outside));
  onCleanup(() => document.removeEventListener("pointerdown", outside));

  return (
    <span class="python-view">
      <button
        ref={button}
        type="button"
        class="ikonknapp"
        aria-label={t("python.view")}
        title={t("python.view")}
        aria-haspopup="dialog"
        aria-expanded={ariaBool(open())}
        aria-controls={panelId}
        onClick={() => {
          const opening = !open();
          setOpen(opening);
          if (opening) queueMicrotask(() => panel?.querySelector<HTMLElement>("input")?.focus());
        }}
      >
        <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M4 7h10M18 7h2M4 17h2M10 17h10" />
          <circle cx="16" cy="7" r="2" />
          <circle cx="8" cy="17" r="2" />
        </svg>
      </button>
      <Show when={open()}>
        <div
          ref={panel}
          id={panelId}
          class="meny python-view-panel"
          role="group"
          aria-label={t("python.view")}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.preventDefault();
              e.stopPropagation();
              close(true);
            }
          }}
        >
          <Choice
            legend={t("python.view.layout")}
            name={`${panelId}-layout`}
            values={LAYOUTS}
            value={settings.layout()}
            label={(v) => t(`python.view.layout.${v}`)}
            onChange={settings.setLayout}
          />
          <fieldset class="python-view-set">
            <legend>{t("python.view.code")}</legend>
            <Check
              label={t("python.view.wrap")}
              help={settings.large() ? t("python.view.wrapLarge") : undefined}
              checked={settings.wrap()}
              disabled={settings.large()}
              onChange={settings.setWrap}
            />
            <Check
              label={t("python.view.liveCheck")}
              help={t("python.view.liveCheckHelp")}
              checked={settings.liveCheck()}
              onChange={settings.setLiveCheck}
            />
            <Check
              label={t("python.view.completion")}
              checked={settings.completion()}
              onChange={settings.setCompletion}
            />
            <Check
              label={t("python.view.keywords")}
              checked={settings.completion() && settings.keywords()}
              disabled={!settings.completion()}
              onChange={settings.setKeywords}
            />
          </fieldset>
          <Choice
            legend={t("python.view.verbosity")}
            name={`${panelId}-verbosity`}
            values={VERBOSITIES}
            value={settings.verbosity()}
            label={(v) => t(`python.view.verbosity.${v}`)}
            onChange={settings.setVerbosity}
          />
        </div>
      </Show>
    </span>
  );
}
