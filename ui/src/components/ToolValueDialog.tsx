import { createSignal, Show, untrack } from "solid-js";
import { api } from "../api";
import { errorText, t, type Key } from "../i18n";
import { tool } from "../layout";
import { toolTitle } from "../customTools";
import { fail } from "../state";
import { apply, asked, cancel, needsValue } from "../tools";
import type { ValueKind, ValueQuestion } from "../generated/dto";
import Dialog from "./Dialog";

const LABELS: Record<ValueKind, Key> = {
  length: "value.length",
  angle: "value.angle",
  corners: "value.corners",
  factor: "value.factor",
  height: "space.height",
  text: "value.text",
};

/** Tallet eller teksten et verktøy spør om. */
function Value(props: { question: ValueQuestion }) {
  // Svaret står i feltet til dialogen lukkes, også når det avvises.
  const { kind, initial } = untrack(() => props.question);
  const [text, setText] = createSignal(initial);
  const [problem, setProblem] = createSignal<string>();

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    try {
      const result = await api.toolValue(text());
      // Klikkene står; bare tallet må rettes.
      if (result.error) setProblem(errorText(result.error));
      else await apply(result);
    } catch (reason) {
      fail(reason);
    }
  }

  return (
    <Dialog title={toolTitle(tool())} onCancel={() => void cancel()}>
      <form onSubmit={(event) => void submit(event).catch(fail)}>
        <label>
          {t(LABELS[kind])}
          <input
            type="text"
            class="field"
            autofocus
            value={text()}
            onInput={(e) => setText(e.currentTarget.value)}
          />
        </label>
        <Show when={kind === "text"}>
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
      <Value question={asked()!} />
    </Show>
  );
}
