import { createSignal, For, Show } from "solid-js";
import { api, type ObjectDto } from "../api";
import { errorText, t } from "../i18n";
import { change } from "../state";
import Dialog from "./Dialog";

const COLORS = [1, 2, 3, 4, 5, 6].map((n) => `--obj-${n}`);

export default function ObjectSettings(props: { object: ObjectDto; onClose: () => void }) {
  const [color, setColor] = createSignal(props.object.color);
  const [width, setWidth] = createSignal(props.object.lineWidth);
  const [range, setRange] = createSignal(props.object.slider);
  const [problem, setProblem] = createSignal<string>();

  async function apply(event: SubmitEvent) {
    event.preventDefault();
    const r = range();
    const result = await change(
      api.updateObject(props.object.id, {
        color: color(),
        lineWidth: width(),
        ...(r && { sliderMin: r.min, sliderMax: r.max, sliderStep: r.step }),
      }),
    );
    if (result?.status === "error") setProblem(errorText(result));
    else props.onClose();
  }

  const field = (key: "min" | "max" | "step") => (
    <label>
      {t(`slider.${key}`)}
      <input
        type="number"
        step="any"
        required
        value={props.object.slider![key]}
        onInput={(e) => setRange({ ...range()!, [key]: e.currentTarget.valueAsNumber })}
      />
    </label>
  );

  return (
    <Dialog title={t("settings.title", { text: props.object.text })} onCancel={props.onClose}>
      <form onSubmit={apply}>
        <fieldset class="swatches">
          <legend>{t("settings.color")}</legend>
          <For each={COLORS}>
            {(value, index) => (
              <label style={{ "--swatch": `var(${value})` }}>
                <input
                  type="radio"
                  name="color"
                  value={value}
                  checked={color() === value}
                  onChange={() => setColor(value)}
                  aria-label={t("settings.colorN", { n: index() + 1 })}
                />
              </label>
            )}
          </For>
        </fieldset>
        <label>
          {t("settings.width")}
          <input
            type="range"
            min="0.5"
            max="8"
            step="0.25"
            value={width()}
            onInput={(e) => setWidth(e.currentTarget.valueAsNumber)}
          />
        </label>
        <Show when={props.object.slider}>
          <div class="slider-range">
            {field("min")}
            {field("max")}
            {field("step")}
          </div>
        </Show>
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
    </Dialog>
  );
}
