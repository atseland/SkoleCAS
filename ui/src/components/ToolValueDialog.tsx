import { createSignal, Show } from "solid-js";
import { api } from "../api";
import { errorText, t, type Key } from "../i18n";
import { tool } from "../layout";
import { toolTitle } from "../customTools";
import { fail } from "../state";
import { apply, cancel, needsValue, setNeedsValue } from "../tools";
import Dialog from "./Dialog";

/** Spørsmålet og startverdien for verktøyene som ikke spør om en lengde. */
const ASKS: Record<string, [Key, string]> = {
  rotate: ["value.angle", "45°"],
  regularPolygon: ["value.corners", "5"],
  dilate: ["value.factor", "2"],
  prism: ["space.height", "3"],
  pyramid: ["space.height", "3"],
  text: ["value.text", ""],
};

/** Tallet et verktøy trenger: lengde, radius, vinkel, faktor eller antall hjørner. */
function Value() {
  const [label, initial] = ASKS[tool()] ?? ["value.length", "3"];
  const [text, setText] = createSignal(initial);
  const [problem, setProblem] = createSignal<string>();

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    try {
      const result = await api.toolValue(text());
      if (result.error) {
        setProblem(errorText(result.error));
        // Klikkene står; bare tallet må rettes.
        setNeedsValue(true);
      } else await apply(result);
    } catch (reason) {
      fail(reason);
    }
  }

  return (
    <Dialog title={toolTitle(tool())} onCancel={() => void cancel()}>
      <form onSubmit={submit}>
        <label>
          {t(label)}
          <input
            type="text"
            class="field"
            autofocus
            value={text()}
            onInput={(e) => setText(e.currentTarget.value)}
          />
        </label>
        <Show when={tool() === "text"}>
          <p class="hint">{t("value.textHint")}</p>
        </Show>
        <Show when={problem()}>
          <p class="error" role="alert">
            {problem()}
          </p>
        </Show>
        <div class="actions">
          <button type="button" onClick={() => void cancel()}>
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

export default function ToolValueDialog() {
  return (
    <Show when={needsValue()}>
      <Value />
    </Show>
  );
}
