import { createSignal, For, Show } from "solid-js";
import { api, type CasRow } from "../api";
import { errorText, t } from "../i18n";
import { fail } from "../state";
import Formula from "./Formula";
import InputError, { type SourcedFailure } from "./InputError";

// Historikken overlever bytte av delapp.
const [history, setHistory] = createSignal<CasRow[]>([]);

export default function CalculatorPanel() {
  const [input, setInput] = createSignal("");
  const [error, setError] = createSignal<SourcedFailure>();

  async function run(event: SubmitEvent) {
    event.preventDefault();
    const source = input();
    if (source.trim() === "") return;
    try {
      const result = await api.calculate(source);
      if (result.status === "error") return setError({ ...result, source });
      setError(undefined);
      setHistory((all) => [...all, result.row].slice(-100));
      setInput("");
    } catch (reason) {
      fail(reason);
    }
  }

  return (
    <div class="panel-body calculator">
      <ol class="cas-rows" aria-label={t("calc.history")} aria-live="polite">
        <For each={history()}>
          {(row) => (
            <li class="calc-row">
              <Formula latex={row.inputLatex} />
              <Show
                when={row.output}
                fallback={<span class="error">{row.error && errorText(row.error)}</span>}
              >
                {(output) => (
                  <output>
                    <Formula latex={`= ${output().latex}`} />
                  </output>
                )}
              </Show>
            </li>
          )}
        </For>
      </ol>
      <Show when={error()}>{(e) => <InputError error={e()} />}</Show>
      <form class="input-row" onSubmit={run}>
        <input
          data-math
          type="text"
          class="field"
          value={input()}
          onInput={(e) => setInput(e.currentTarget.value)}
          aria-label={t("calc.input")}
          autocomplete="off"
          spellcheck={false}
        />
        <button type="submit" class="primary">
          {t("calc.run")}
        </button>
      </form>
    </div>
  );
}
