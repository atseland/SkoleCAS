// Egenskapene til ett eller flere objekter, i dialogen «Egenskaper» («Ferdig», Escape lukker).
// Endringene gjelder med en gang. Bare feltene brukeren endrer, sendes, så forskjeller mellom
// objektene ellers beholdes.
import {
  createDeferred,
  createSignal,
  createStore,
  For,
  onCleanup,
  onSettled,
  Show,
  snapshot,
} from "solid-js";
import { api, type ObjectPatch } from "../api";
import { errorText, t, type Key } from "../i18n";
import { prefsApi, type ObjectProps } from "../prefsApi";
import { change, fail, objects } from "../state";
import { currentSurface, onSurface } from "../transport";
import { cameras, sizes, viewportOf } from "../viewstate";
import DecimalInput from "./DecimalInput";
import { Check, Choice } from "./SettingsPreferences";
import { OBJECT_PALETTE } from "../generated/contract";
import { cssColors } from "../canvas";
import { colors } from "../theme";
import SettingsTabs from "./SettingsTabs";
import { serial } from "../queue";
import { onPendingEdits } from "../documentScope";

/** Hvor en glider som slås på, legges: øverst til venstre i det synlige utsnittet. */
function sliderPlace(taken: number): [number, number] {
  const size = sizes.graphics[0]() ?? { width: 800, height: 600 };
  const vp = viewportOf(cameras.graphics[0](), size);
  const unit = (vp.xmax - vp.xmin) / vp.widthPx;
  return [vp.xmin + 24 * unit, vp.ymax - (90 + 44 * taken) * unit];
}

function Form(props: { found: ObjectProps[]; onClose: () => void }) {
  // oxlint-disable-next-line solid/reactivity -- utkastet starter fra verdiene som ble hentet da skjemaet åpnet
  const first = props.found[0];
  const single = () => props.found.length === 1;
  const [values, setValues] = createStore<ObjectProps>({ ...first });
  const changed = new Set<keyof ObjectProps>();
  const [problem, setProblem] = createSignal<string>();
  const slider = () => objects().find((o) => o.id === first.id)?.slider ?? undefined;
  const [range, setRange] = createSignal<{ min: number; max: number; step: number }>();

  /** Endringene sendes i rekkefølge, og det som er skrevet siden sist, tas med i neste pakke. */
  const saves = serial();
  const home = currentSurface();
  let rangeChanged = false;
  /** Løses til `true` når alt er godtatt av motoren (eller ikke var noe å sende). */
  function commit(): Promise<boolean> {
    // Dialogen hører til flaten den ble åpnet på; en lagring ved lukking (etter et flatebytte) skal dit.
    return onSurface(home, () =>
      saves(async () => {
        const patch: Record<string, unknown> = {};
        const sent = [...changed];
        for (const key of sent) patch[key] = snapshot(values)[key];
        changed.clear();
        const ids = props.found.map((p) => p.id);
        if (patch.sliderShown) {
          const taken = objects()
            .filter((o) => o.slider)
            .findIndex((o) => o.id === first.id);
          patch.sliderAt = sliderPlace(Math.max(0, taken));
        }
        // Området finnes bare å endre for ett objekt.
        const r = range();
        const sendRange = r && rangeChanged;
        if (r && sendRange)
          Object.assign(patch, { sliderMin: r.min, sliderMax: r.max, sliderStep: r.step });
        rangeChanged = false;
        if (Object.keys(patch).length === 0) return true;
        const result = await change(api.updateObjects(ids, patch as ObjectPatch));
        if (!result) return true;
        if (result.status === "error") {
          // Utkastet beholdes og sendes på nytt ved neste forsøk.
          for (const key of sent) changed.add(key);
          if (sendRange) rangeChanged = true;
          setProblem(errorText(result));
          return false;
        }
        setProblem(undefined);
        return true;
      }).catch((reason) => (fail(reason), false)),
    );
  }
  // Ctrl/⌘+S og bytte av dokument venter på det som er skrevet i feltene her. Avvises det, kastes
  // feilen, så lagringen stopper (som for Python-filer); feilen står også i dialogen.
  onSettled(() =>
    onPendingEdits(async () => {
      if (!(await commit())) throw new Error(problem() ?? t("props.rejected"));
    }),
  );

  function set<K extends keyof ObjectProps>(key: K, value: ObjectProps[K], now = true) {
    changed.add(key);
    setValues((draft) => {
      draft[key] = value;
    });
    if (now) void commit();
  }

  /** «Ferdig»: det som venter, sendes før dialogen lukkes. */
  async function done() {
    if (await commit()) props.onClose();
  }
  // Visningen kan lukkes utenfra (Escape, bytte av delapp); det som er skrevet, går da med.
  onCleanup(() => void commit());

  // Tastaturet følger med inn i visningen, så Escape virker, og tilbake til raden når den lukkes.
  let form!: HTMLFormElement;
  const before = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  const beforeObject = before?.getAttribute("data-a11y-object");
  onSettled(() => {
    form
      .querySelector<HTMLElement>("button, input, select, textarea")
      ?.focus({ preventScroll: true });
    return () => {
      // Raden kan være tegnet på nytt mens visningen var åpen (ny beskrivelse); finn den igjen.
      // Står fokus ikke lenger på en rad, går det til raden som er valgt i objektlisten, om den er
      // åpen.
      requestAnimationFrame(() => {
        if (document.activeElement && document.activeElement !== document.body) return;
        const row = before?.isConnected
          ? before
          : document.querySelector<HTMLElement>(
              beforeObject
                ? `[data-a11y-object="${CSS.escape(beforeObject)}"]`
                : '.a11y-navigator.open [data-a11y-object][aria-pressed="true"]',
            );
        row?.focus({ preventScroll: true });
      });
    };
  });

  const text = (
    key: "name" | "definition" | "caption" | "condition",
    label: Key,
    placeholder = "",
  ) => (
    <label class="field-row">
      <span>{t(label)}</span>
      <input
        type="text"
        class="field"
        value={values[key]}
        placeholder={placeholder}
        autocomplete="off"
        autocapitalize="off"
        spellcheck="false"
        onInput={(e) => set(key, e.currentTarget.value, false)}
        onChange={() => void commit()}
      />
    </label>
  );

  const number = (
    key: "lineWidth" | "pointSize" | "fillOpacity",
    label: Key,
    min: number,
    max: number,
    step: number,
  ) => (
    <label class="field-row">
      <span>{t(label)}</span>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={values[key]}
        onInput={(e) => set(key, e.currentTarget.valueAsNumber, false)}
        onChange={() => void commit()}
      />
    </label>
  );

  const basic = () => (
    <>
      <Show when={single()}>
        {text("name", "props.name")}
        {text("definition", "props.definition")}
      </Show>
      {text("caption", "props.caption")}
      <Check
        label={t("props.visible")}
        checked={values.visible}
        onChange={(v) => set("visible", v)}
      />
      <Check label={t("props.trace")} checked={values.trace} onChange={(v) => set("trace", v)} />
      <Check
        label={t("props.showLabel")}
        checked={values.labelVisible}
        onChange={(v) => set("labelVisible", v)}
      />
      <Choice
        label={t("props.labelContent")}
        value={values.labelContent}
        options={(["name", "nameAndValue", "value", "caption"] as const).map((v) => [
          v,
          t(`props.labelContent.${v}`),
        ])}
        onChange={(v) => {
          set("labelContent", v);
          set("labelVisible", true);
        }}
      />
      <Show when={props.found.every((p) => p.hasSlider)}>
        <Check
          label={t("props.sliderShown")}
          checked={values.sliderShown}
          onChange={(v) => set("sliderShown", v)}
        />
        <Show when={single() && slider()}>
          {(found) => (
            <div class="slider-range">
              <For each={["min", "max", "step"] as const}>
                {(key) => (
                  <label>
                    {t(`slider.${key}`)}
                    <DecimalInput
                      value={found()[key]}
                      onValue={(value) => {
                        setRange({ ...(range() ?? found()), [key]: value });
                        rangeChanged = true;
                        void commit();
                      }}
                    />
                  </label>
                )}
              </For>
            </div>
          )}
        </Show>
      </Show>
    </>
  );

  /** Fargen objektet har, som `#rrggbb`: palettfargene slås opp i temaet. */
  const shownColor = () => {
    colors();
    return cssColors(document.documentElement)(values.color || OBJECT_PALETTE[0]);
  };

  const colour = () => (
    <>
      <fieldset class="swatches">
        <legend>{t("props.palette")}</legend>
        <For each={[...OBJECT_PALETTE]}>
          {(value, index) => (
            <label style={{ "--swatch": `var(${value})` }}>
              <input
                type="radio"
                name="color"
                value={value}
                checked={values.color === value}
                onChange={() => set("color", value)}
                aria-label={t("props.colorN", { n: index() + 1 })}
              />
            </label>
          )}
        </For>
      </fieldset>
      <label class="field-row">
        <span>{t("props.customColor")}</span>
        <input
          type="color"
          value={shownColor()}
          onInput={(e) => set("color", e.currentTarget.value, false)}
          onChange={() => void commit()}
        />
      </label>
      {dynamicColour()}
    </>
  );

  // Farge regnet ut av andre objekter.
  type ColorMode = "static" | "hue" | "rgb";
  const colorMode = (): ColorMode =>
    values.colorRule.length === 3 ? "rgb" : values.colorRule.length === 1 ? "hue" : "static";
  const chooseColorMode = (mode: ColorMode) =>
    set("colorRule", mode === "rgb" ? ["1", "0", "0"] : mode === "hue" ? ["0.5"] : []);
  const dynamicColour = () => (
    <fieldset class="dynamic-colour">
      <legend>{t("props.dynamicColor")}</legend>
      <Choice
        label={t("props.colorMode")}
        value={colorMode()}
        options={(["static", "hue", "rgb"] as const).map((v) => [v, t(`props.colorMode.${v}`)])}
        onChange={chooseColorMode}
      />
      <For each={values.colorRule.map((_, i) => i)}>
        {(i) => (
          <label class="field-row">
            <span>
              {t(
                colorMode() === "hue"
                  ? "props.hue"
                  : (["props.red", "props.green", "props.blue"] as const)[i],
              )}
            </span>
            <input
              type="text"
              class="field"
              value={values.colorRule[i]}
              autocomplete="off"
              spellcheck="false"
              onInput={(e) =>
                set(
                  "colorRule",
                  values.colorRule.map((v, at) => (at === i ? e.currentTarget.value : v)),
                  false,
                )
              }
              onChange={() => void commit()}
            />
          </label>
        )}
      </For>
    </fieldset>
  );

  const style = () => (
    <>
      {number("lineWidth", "props.lineWidth", 0.5, 12, 0.25)}
      <Choice
        label={t("props.dash")}
        value={values.dash}
        options={(["auto", "solid", "dashed", "dotted", "dashDot"] as const).map((v) => [
          v,
          t(`props.dash.${v}`),
        ])}
        onChange={(v) => set("dash", v)}
      />
      <Choice
        label={t("props.pointStyle")}
        value={values.pointStyle}
        options={(["dot", "ring", "cross", "square", "diamond"] as const).map((v) => [
          v,
          t(`props.pointStyle.${v}`),
        ])}
        onChange={(v) => set("pointStyle", v)}
      />
      {number("pointSize", "props.pointSize", 1, 20, 0.5)}
      {number("fillOpacity", "props.fillOpacity", 0, 1, 0.05)}
    </>
  );

  const advanced = () => (
    <>
      {text("condition", "props.condition", "a > 2")}
      <label class="field-row">
        <span>{t("props.layer")}</span>
        <input
          type="number"
          min="0"
          max="9"
          step="1"
          required
          value={values.layer}
          onInput={(e) => {
            const value = e.currentTarget.valueAsNumber;
            if (Number.isInteger(value)) set("layer", Math.min(9, Math.max(0, value)), false);
          }}
          onChange={() => {
            void commit();
          }}
        />
      </label>
      <Check label={t("props.fixed")} checked={values.fixed} onChange={(v) => set("fixed", v)} />
      <Check
        label={t("props.selectable")}
        checked={values.selectable}
        onChange={(v) => set("selectable", v)}
      />
    </>
  );

  return (
    <form
      ref={form}
      class="egenskaper-skjema"
      onSubmit={(event) => {
        event.preventDefault();
        void done();
      }}
    >
      <div class="egenskaper-innhold">
        <SettingsTabs
          class="segment"
          label={t("props.tabs")}
          tabs={[
            { id: "basic", label: t("props.tab.basic"), content: basic },
            {
              id: "look",
              label: t("props.tab.look"),
              content: () => (
                <>
                  {colour()}
                  {style()}
                </>
              ),
            },
            { id: "advanced", label: t("props.tab.advanced"), content: advanced },
          ]}
        />
        <Show when={problem()}>
          <p class="error" role="alert">
            {problem()}
          </p>
        </Show>
      </div>
      <div class="egenskaper-fot">
        <span class="hint">{t("props.immediate")}</span>
        <button type="submit" class="primar">
          {t("props.done")}
        </button>
      </div>
    </form>
  );
}

/** Tittelen på dialogen: navnet på objektet, eller hvor mange som endres. */
export function propertiesTitle(ids: number[]) {
  if (ids.length > 1) return t("props.titleMany", { count: ids.length });
  const name = objects().find((o) => o.id === ids[0])?.name;
  return name ? t("props.title", { text: name }) : t("props.titleObject");
}

export default function SettingsProperties(props: { ids: number[]; onClose: () => void }) {
  const found = createDeferred<ObjectProps[] | undefined>(
    () =>
      prefsApi.objectProps(props.ids).then(
        (all) => {
          if (all.length === 0) props.onClose();
          return all;
        },
        (reason) => (fail(reason), props.onClose(), []),
      ),
    { loadingValue: undefined },
  );
  return (
    <Show when={found()?.length ? found() : undefined}>
      {(list) => (
        <div class="panel-body egenskaper" role="region" aria-label={propertiesTitle(props.ids)}>
          <Form found={list()} onClose={props.onClose} />
        </div>
      )}
    </Show>
  );
}
