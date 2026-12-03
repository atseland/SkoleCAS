import { createSignal, Show } from "solid-js";
import { api } from "../api";
import { errorText, t, type Key } from "../i18n";
import { tool } from "../layout";
import { fail } from "../state";
import { apply, cancel, needsValue, setNeedsValue } from "../tools";
import Dialog from "./Dialog";

/** Tallet et verktøy trenger: lengde, radius, vinkel, faktor eller antall hjørner. */
function Value() {
  const initial: Record<string, string> = { rotate: "45°", regularPolygon: "5", dilate: "2", /* dynamics */ text: "" };
  const [text, setText] = createSignal(initial[tool()] ?? "3");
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
    <Dialog title={t(`tool.${tool()}` as Key)} onCancel={() => void cancel()}>
      <form onSubmit={submit}>
        <label>
          {t(/* --- dynamics --- */ tool() === "text" ? "value.text" : /* --- 3d --- */ tool() === "prism" || tool() === "pyramid" ? "space.height" : tool() === "rotate" ? "value.angle" : tool() === "regularPolygon" ? "value.corners" : tool() === "dilate" ? "value.factor" : "value.length")}
          <input
            type="text"
            class="field"
            autofocus
            value={text()}
            onInput={(e) => setText(e.currentTarget.value)}
          />
        </label>
        {/* --- dynamics --- */}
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
