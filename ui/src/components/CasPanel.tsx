import { createSignal, For, Show } from "solid-js";
import { api, type CasMode } from "../api";
import { arrowNav } from "../focus";
import { errorText, t } from "../i18n";
import { insert } from "../keyboard";
import { casRows, change } from "../state";
import Formula from "./Formula";
import Icon from "./Icon";
import InputError, { type SourcedFailure } from "./InputError";

const MODES: CasMode[] = [
  "exact",
  "numeric",
  "solve",
  "factor",
  "expand",
  "derivative",
  "integral",
];

export default function CasPanel() {
  let field!: HTMLInputElement;
  const [input, setInput] = createSignal("");
  const [editing, setEditing] = createSignal<number>();
  const [error, setError] = createSignal<SourcedFailure>();
  let busy = false;
  const target = () => editing() ?? casRows().length + 1;

  async function run(mode: CasMode) {
    const source = input();
    if (busy || source.trim() === "") return field.focus();
    busy = true;
    const result = await change(api.casEval(target(), source, mode));
    busy = false;
    if (!result) return;
    if (result.status === "error") setError({ ...result, source });
    else reset();
    field.focus();
  }

  function reset() {
    setInput("");
    setEditing(undefined);
    setError(undefined);
  }

  function edit(row: number, text: string) {
    setEditing(row);
    setInput(text);
    setError(undefined);
    field.focus();
  }

  function reference(row: number) {
    field.focus();
    insert(`$${row}`);
  }

  return (
    <div class="panel-body">
      <ol class="cas-rows" aria-label={t("cas.rows")}>
        <For each={casRows()}>
          {(row) => (
            <li class="cas-row" classList={{ selected: editing() === row.row }}>
              <button
                type="button"
                class="cas-number"
                aria-label={t("cas.reference", { row: row.row })}
                title={t("cas.reference", { row: row.row })}
                onClick={() => reference(row.row)}
              >
                {row.row}
              </button>
              <div class="row-body">
                <button
                  type="button"
                  class="definition"
                  title={t("cas.edit", { row: row.row })}
                  onClick={() => edit(row.row, row.input)}
                >
                  <Show when={row.inputLatex} fallback={<code>{row.input}</code>}>
                    <Formula latex={row.inputLatex} />
                  </Show>
                </button>
                <span class="badge">{t(`cas.mode.${row.mode}`)}</span>
                <Show when={row.output}>
                  {(output) => (
                    <output classList={{ echo: row.status === "echo" }}>
                      <Formula
                        latex={`${row.mode === "numeric" ? "\\approx" : "\\rightarrow"} ${output().latex}`}
                      />
                    </output>
                  )}
                </Show>
                <Show when={row.status === "echo" && row.mode !== "exact"}>
                  <p class="hint">{t("cas.echo")}</p>
                </Show>
                <Show when={row.error}>
                  {(e) => (
                    <p class="error" role="status">
                      {errorText(e())}
                    </p>
                  )}
                </Show>
              </div>
              <button
                type="button"
                class="icon-button"
                aria-label={t("cas.delete", { row: row.row })}
                onClick={() => {
                  reset();
                  void change(api.casDelete(row.row));
                }}
              >
                <Icon name="close" />
              </button>
            </li>
          )}
        </For>
      </ol>
      <Show when={error()}>{(e) => <InputError error={e()} />}</Show>
      <form
        class="cas-entry"
        onSubmit={(event) => {
          event.preventDefault();
          void run(casRows().find((r) => r.row === editing())?.mode ?? "exact");
        }}
      >
        <Show when={editing()}>
          <p class="hint">
            {t("cas.editing", { row: editing()! })}{" "}
            <button type="button" onClick={reset}>
              {t("common.cancel")}
            </button>
          </p>
        </Show>
        <div class="input-row">
          <span class="cas-number" aria-hidden="true">
            {target()}
          </span>
          <input
            ref={field}
            data-math
            type="text"
            class="field"
            value={input()}
            onInput={(e) => setInput(e.currentTarget.value)}
            onKeyDown={(event) => {
              if (event.key === "Escape" && editing()) {
                event.preventDefault();
                reset();
              }
            }}
            placeholder={t("cas.placeholder")}
            aria-label={t("cas.input", { row: target() })}
            aria-invalid={error() !== undefined}
            autocomplete="off"
            autocapitalize="off"
            spellcheck={false}
          />
        </div>
        <div class="modes" role="toolbar" aria-label={t("cas.modes")} onKeyDown={arrowNav}>
          <For each={MODES}>
            {(mode) => (
              <button type="button" class="chip" onClick={() => void run(mode)}>
                {t(`cas.mode.${mode}`)}
              </button>
            )}
          </For>
        </div>
      </form>
    </div>
  );
}
