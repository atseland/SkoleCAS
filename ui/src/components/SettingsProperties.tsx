// Egenskapsdialogen for ett eller flere objekter. Bare feltene brukeren endrer, sendes, så
// forskjeller mellom objektene ellers beholdes.
import { createResource, createSignal, For, Show } from "solid-js";
import { createStore, unwrap } from "solid-js/store";
import { api } from "../api";
import { errorText, t, type Key } from "../i18n";
import { prefsApi, type ObjectProps, type PropsPatch } from "../prefsApi";
import { change, fail, objects } from "../state";
import { cameras, sizes, viewportOf } from "../viewstate";
import DecimalInput from "./DecimalInput";
import Dialog from "./Dialog";
import Formula from "./Formula";
import { Check, Choice } from "./SettingsPreferences";
import { OBJECT_PALETTE } from "../generated/contract";
import { cssColors } from "../canvas";
import { colors } from "../theme";
import SettingsTabs from "./SettingsTabs";


/** Hvor en glider som slås på, legges: øverst til venstre i det synlige utsnittet. */
function sliderPlace(taken: number): [number, number] {
  const size = sizes.graphics[0]() ?? { width: 800, height: 600 };
  const vp = viewportOf(cameras.graphics[0](), size);
  const unit = (vp.xmax - vp.xmin) / vp.widthPx;
  return [vp.xmin + 24 * unit, vp.ymax - (90 + 44 * taken) * unit];
}

function Form(props: { found: ObjectProps[]; onClose: () => void }) {
  const first = props.found[0];
  const single = props.found.length === 1;
  const [values, setValues] = createStore<ObjectProps>({ ...first });
  const changed = new Set<keyof ObjectProps>();
  const [problem, setProblem] = createSignal<string>();
  const slider = () => objects().find((o) => o.id === first.id)?.slider ?? undefined;
  const [range, setRange] = createSignal<{ min: number; max: number; step: number }>();

  function set<K extends keyof ObjectProps>(key: K, value: ObjectProps[K]) {
    changed.add(key);
    setValues(key, value as never);
  }

  async function apply(event: SubmitEvent) {
    event.preventDefault();
    const patch: Record<string, unknown> = {};
    for (const key of changed) patch[key] = unwrap(values)[key];
    const ids = props.found.map((p) => p.id);
    if (changed.has("sliderShown") && values.sliderShown) {
      const taken = objects().filter((o) => o.slider).findIndex((o) => o.id === first.id);
      patch.sliderAt = sliderPlace(Math.max(0, taken));
    }
    if (changed.size > 0) {
      const result = await change(prefsApi.setProps(ids, patch as PropsPatch));
      if (!result) return;
      if (result.status === "error") return setProblem(errorText(result.error));
    }
    const r = range();
    if (r) {
      const result = await change(
        api.updateObject(first.id, { sliderMin: r.min, sliderMax: r.max, sliderStep: r.step }),
      );
      if (result?.status === "error") return setProblem(errorText(result));
    }
    props.onClose();
  }

  const text = (key: "name" | "definition" | "caption" | "condition", label: Key, placeholder = "") => (
    <label class="field-row">
      <span>{t(label)}</span>
      <input
        type="text"
        class="field"
        value={values[key]}
        placeholder={placeholder}
        autocomplete="off"
        autocapitalize="off"
        spellcheck={false}
        onInput={(e) => set(key, e.currentTarget.value)}
      />
    </label>
  );

  const number = (key: "lineWidth" | "pointSize" | "fillOpacity", label: Key, min: number, max: number, step: number) => (
    <label class="field-row">
      <span>{t(label)}</span>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={values[key]}
        onInput={(e) => set(key, e.currentTarget.valueAsNumber)}
      />
    </label>
  );

  const basic = () => (
    <>
      <Show when={single}>
        {text("name", "props.name")}
        {text("definition", "props.definition")}
      </Show>
      {text("caption", "props.caption")}
      <Check label={t("props.visible")} checked={values.visible} onChange={(v) => set("visible", v)} />
      <Check label={t("props.trace")} checked={values.trace} onChange={(v) => set("trace", v)} />
      <Check label={t("props.showLabel")} checked={values.labelVisible} onChange={(v) => set("labelVisible", v)} />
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
        <Check label={t("props.sliderShown")} checked={values.sliderShown} onChange={(v) => set("sliderShown", v)} />
        <Show when={single && slider()}>
          {(found) => (
            <div class="slider-range">
              <For each={["min", "max", "step"] as const}>
                {(key) => (
                  <label>
                    {t(`slider.${key}`)}
                    <DecimalInput
                      value={found()[key]}
                      onValue={(value) => setRange({ ...(range() ?? found()), [key]: value })}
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
          onInput={(e) => set("color", e.currentTarget.value)}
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
              {t(colorMode() === "hue" ? "props.hue" : (["props.red", "props.green", "props.blue"] as const)[i])}
            </span>
            <input
              type="text"
              class="field"
              value={values.colorRule[i]}
              autocomplete="off"
              spellcheck={false}
              onInput={(e) =>
                set("colorRule", values.colorRule.map((v, at) => (at === i ? e.currentTarget.value : v)))
              }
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
            if (Number.isInteger(value)) set("layer", Math.min(9, Math.max(0, value)));
          }}
        />
      </label>
      <Check label={t("props.fixed")} checked={values.fixed} onChange={(v) => set("fixed", v)} />
      <Check label={t("props.selectable")} checked={values.selectable} onChange={(v) => set("selectable", v)} />
    </>
  );

  return (
    <form class="wide-form" onSubmit={apply}>
      <SettingsTabs
        label={t("props.tabs")}
        tabs={[
          { id: "basic", label: t("props.tab.basic"), content: basic },
          { id: "colour", label: t("props.tab.colour"), content: colour },
          { id: "style", label: t("props.tab.style"), content: style },
          { id: "advanced", label: t("props.tab.advanced"), content: advanced },
        ]}
      />
      <Show when={problem()}>
        <p class="error" role="alert">
          {problem()}
        </p>
      </Show>
      <div class="actions">
        <button type="button" onClick={props.onClose}>
          {t("common.cancel")}
        </button>
        <button type="submit" class="primary">
          {t("common.ok")}
        </button>
      </div>
    </form>
  );
}

export default function SettingsProperties(props: { ids: number[]; onClose: () => void }) {
  const [found] = createResource(
    () => props.ids,
    (ids) =>
      prefsApi.objectProps(ids).then(
        (all) => {
          if (all.length === 0) props.onClose();
          return all;
        },
        (reason) => (fail(reason), props.onClose(), []),
      ),
  );
  // Navnet i tittelen og formelen satt under, ikke den rå inntastingen.
  const shown = () =>
    props.ids.length === 1 ? objects().find((o) => o.id === props.ids[0]) : undefined;
  const title = () => {
    const all = found() ?? [];
    if (all.length > 1) return t("props.titleMany", { count: all.length });
    const name = shown()?.name;
    return name ? t("props.title", { text: name }) : t("props.titleObject");
  };
  return (
    <Show when={found()?.length}>
      <Dialog
        title={title()}
        subtitle={
          <Show when={shown()}>{(o) => <Formula latex={o().latex} text={o().text} />}</Show>
        }
        onCancel={props.onClose}
      >
        <Form found={found()!} onClose={props.onClose} />
      </Dialog>
    </Show>
  );
}
