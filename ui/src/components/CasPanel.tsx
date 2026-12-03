// CAS-visningen: nummererte rader med hver sin inntasting og sitt svar. `$n` følger svaret på rad
// n, `#n` kopierer det. Alt regnes ut i Rust.
import { createEffect, createSignal, For, Index, Show } from "solid-js";
import { api, type CasMode, type CasRow } from "../api";
import { documentEpoch, onNewDocument } from "../documentScope";
import { arrowNav } from "../focus";
import { errorText, t } from "../i18n";
import { insert } from "../keyboard";
import { setTool, tool } from "../layout";
import { casRows, change, objects } from "../state";
import "../styles/cas.css";
import { inform } from "../toast";
import { announce, speak } from "../a11y";
import Formula from "./Formula";
import Icon from "./Icon";
import InputError, { type SourcedFailure } from "./InputError";
import SubstituteDialog from "./CasSubstituteDialog";

const MODES: CasMode[] = [
  "exact",
  "numeric",
  "keep",
  "solve",
  "nSolve",
  "factor",
  "expand",
  "derivative",
  "integral",
];
/** Knappene som utfører en kommando; Enter på en slik rad beholder den. */
const COMMANDS: CasMode[] = ["solve", "nSolve", "factor", "expand", "derivative", "integral"];

const SIGNS: Partial<Record<CasMode, string>> = {
  exact: "=",
  numeric: "\\approx",
  keep: "\\checkmark",
};

/** Tegnet foran svaret. Likninger og definisjoner står etter en pil, så det ikke blir to
 * likhetstegn; kommandoene bruker alltid pil. */
function sign(mode: CasMode, output: string): string {
  if (mode !== "keep" && output.includes("=")) return "\\rightarrow";
  return SIGNS[mode] ?? "\\rightarrow";
}

type RowFailure = SourcedFailure & { row: number };

// Uferdige inntastinger overlever bytte av delapp.
const [drafts, setDrafts] = createSignal<Record<number, string>>({});
// --- flyt --- Utkastene viser til radene i dokumentet.
onNewDocument(() => setDrafts({}));

export default function CasPanel() {
  let list!: HTMLOListElement;
  const [active, setActive] = createSignal<number>();
  const [error, setError] = createSignal<RowFailure>();
  const [substituting, setSubstituting] = createSignal<number>();
  /** Utregningene kjøres i rekkefølge, så en Enter som kommer tett ikke går tapt. */
  let queue: Promise<unknown> = Promise.resolve();

  const count = () => casRows().length;
  /** Radene og den tomme raden nederst. */
  const slots = (): (CasRow | undefined)[] => [...casRows(), undefined];
  const current = () => Math.min(active() ?? count() + 1, count() + 1);
  const text = (row: number) => drafts()[row] ?? casRows()[row - 1]?.input ?? "";
  const changed = (row: number) => {
    const draft = drafts()[row];
    return draft !== undefined && draft !== (casRows()[row - 1]?.input ?? "");
  };

  function focusRow(row: number) {
    const at = Math.max(1, Math.min(row, count() + 1));
    setActive(at);
    list.querySelector<HTMLInputElement>(`[data-cas-row="${at}"]`)?.focus();
  }

  function setDraft(row: number, value: string | undefined) {
    setDrafts((all) => {
      const next = { ...all };
      if (value === undefined) delete next[row];
      else next[row] = value;
      return next;
    });
    if (error()?.row === row) setError(undefined);
  }

  const casOnly = (saved: CasRow) =>
    saved.defines && !saved.shown && !objects().some((o) => o.name === saved.defines)
      ? saved.defines
      : undefined;

  const enterMode = (row: number): CasMode => {
    const own = casRows()[row - 1]?.mode;
    return own && COMMANDS.includes(own) ? own : "exact";
  };

  function run(row: number, mode: CasMode, advance: boolean) {
    let source = text(row);
    // En knapp på den tomme raden virker på svaret over.
    if (source.trim() === "" && !advance && row > 1 && row === count() + 1) source = `$${row - 1}`;
    if (source.trim() === "") return focusRow(row);
    const born = documentEpoch();
    // En utregning som venter i køen, skal ikke havne i et nytt dokument.
    queue = queue.then(() => (born === documentEpoch() ? evaluate(row, source, mode, advance) : undefined));
  }

  async function evaluate(row: number, source: string, mode: CasMode, advance: boolean) {
    const born = documentEpoch();
    const result = await change(api.casEval(row, source, mode));
    if (!result || born !== documentEpoch()) return;
    // Har brukeren gått videre i mellomtiden, blir markøren stående.
    const stayed = current() === row;
    if (result.status === "error") {
      setDraft(row, source);
      setError({ ...result, source, row });
    } else if (text(row) === source || text(row) === result.row.input) {
      // Er raden skrevet videre på, beholdes det nye utkastet.
      setDraft(row, undefined);
    }
    if (stayed) focusRow(advance && result.status === "ok" ? row + 1 : row);
    // --- a11y --- Svaret leses opp; feil har sin egen varsling.
    if (result.status === "ok") {
      const { output, error } = result.row;
      if (output) announce(`${t("a11y.row", { row })}: ${await speak(output.text)}`);
      else if (error) announce(`${t("a11y.row", { row })}: ${errorText(error)}`);
    }
  }

  function keys(event: KeyboardEvent, row: number) {
    if (event.isComposing) return;
    if (event.key === "Enter") {
      const mode = event.ctrlKey || event.metaKey ? "numeric" : event.altKey ? "keep" : undefined;
      run(row, mode ?? enterMode(row), true);
    } else if (event.key === "ArrowUp") focusRow(row - 1);
    else if (event.key === "ArrowDown") focusRow(row + 1);
    else if (event.key === "Escape" && casRows()[row - 1] && changed(row)) discard(row);
    else return;
    event.preventDefault();
  }

  // --- flyt --- Escape tar tilbake den lagrede raden; det forkastede kan hentes igjen. Den nye
  // raden nederst har ingenting å gå tilbake til, og beholder teksten.
  function discard(row: number) {
    const draft = drafts()[row]!;
    const saved = casRows()[row - 1]?.input;
    setDraft(row, undefined);
    inform(t("flow.casDiscarded", { row }), "info", {
      action: {
        label: t("flow.undo"),
        run: () => {
          setDrafts((all) => ({ ...all, [row]: draft }));
          if (list.isConnected) focusRow(row);
        },
      },
      valid: () => drafts()[row] === undefined && casRows()[row - 1]?.input === saved,
    });
  }

  function reference(row: number, copy: boolean) {
    focusRow(current() > row ? current() : count() + 1);
    insert(`${copy ? "#" : "$"}${row}`);
  }

  async function remove(row: number) {
    setDrafts({});
    setError(undefined);
    await change(api.casDelete(row));
    focusRow(row);
  }

  async function show(row: number, shown: boolean) {
    const result = await change(api.casShow(row, shown));
    if (result?.status === "error") setError({ ...result, source: text(row), row });
    else setError(undefined);
  }

  function substitute(variable: string, value: string) {
    let row = substituting()!;
    setSubstituting(undefined);
    let source = text(row).trim();
    if (source === "" && row > 1) source = `$${row - 1}`;
    // En definisjon beholdes; innsettingen skrives på en ny rad som viser til den.
    else if (source.includes(":=")) [source, row] = [`$${row}`, count() + 1];
    if (source === "") return focusRow(row);
    setDraft(row, `Substituer(${source}, ${variable} = ${value})`);
    run(row, "exact", false);
  }

  // Verktøyet «Sett inn» i verktøylista åpner dialogen for den valgte raden.
  createEffect(() => {
    if (tool() !== "substitute") return;
    setTool("move");
    setSubstituting(current());
  });

  return (
    <div class="panel-body cas-panel">
      <div
        class="modes cas-modes"
        role="toolbar"
        aria-label={t("cas.modes")}
        onKeyDown={arrowNav}
        // Markøren blir stående i raden når en knapp klikkes.
        onPointerDown={(e) => e.preventDefault()}
        onMouseDown={(e) => e.preventDefault()}
      >
        <For each={MODES}>
          {(mode) => (
            <button type="button" class="chip" onClick={() => run(current(), mode, false)}>
              {t(`cas.mode.${mode}`)}
            </button>
          )}
        </For>
        <button type="button" class="chip" onClick={() => setSubstituting(current())}>
          {t("cas.mode.substitute")}
        </button>
      </div>
      <ol ref={list} class="cas-rows" aria-label={t("cas.rows")}>
        <Index each={slots()}>
          {(slot, index) => {
            const row = index + 1;
            const failure = () => (error()?.row === row ? error() : undefined);
            return (
              <li class="cas-row" classList={{ selected: current() === row }}>
                <Show
                  when={slot()}
                  fallback={
                    <span class="cas-number" aria-hidden="true">
                      {row}
                    </span>
                  }
                >
                  <button
                    type="button"
                    class="cas-number"
                    aria-label={t("cas.reference", { row })}
                    title={t("cas.referenceHelp", { row })}
                    onPointerDown={(e) => e.preventDefault()}
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={(e) => reference(row, e.shiftKey)}
                  >
                    {row}
                  </button>
                </Show>
                <div class="row-body">
                  <form
                    onSubmit={(event) => {
                      event.preventDefault();
                      run(row, enterMode(row), true);
                    }}
                  >
                    <input
                      // --- help ---
                      data-complete="cas"
                      role="combobox"
                      aria-autocomplete="list"
                      aria-expanded="false"
                      aria-controls="completions"
                      data-math
                      data-cas-row={row}
                      type="text"
                      class="field cas-input"
                      value={text(row)}
                      onInput={(e) => setDraft(row, e.currentTarget.value)}
                      onFocus={() => setActive(row)}
                      onKeyDown={(event) => keys(event, row)}
                      placeholder={slot() ? undefined : t("cas.placeholder")}
                      aria-label={t("cas.input", { row })}
                      aria-invalid={failure() !== undefined}
                      aria-describedby={failure() ? `cas-error-${row}` : undefined}
                      autocomplete="off"
                      autocapitalize="off"
                      spellcheck={false}
                    />
                  </form>
                  <Show when={failure()}>{(e) => <InputError error={e()} id={`cas-error-${row}`} />}</Show>
                  <Show when={changed(row) && slot() && !failure()}>
                    <p class="hint">{t("cas.pending")}</p>
                  </Show>
                  <Show when={!changed(row) && slot()}>
                    {(saved) => (
                      <>
                        <Show when={saved().output}>
                          {(output) => (
                            <output classList={{ echo: saved().status === "echo" }}>
                              <Formula
                                latex={`${sign(saved().mode, output().text)} ${output().latex}`}
                                text={output().text}
                                lead={
                                  sign(saved().mode, output().text) === "="
                                    ? "a11y.equals"
                                    : saved().mode === "numeric"
                                      ? "a11y.approx"
                                      : "a11y.gives"
                                }
                              />
                            </output>
                          )}
                        </Show>
                        {/* --- flyt --- Definisjoner står ikke i algebrafeltet av seg selv. */}
                        <Show when={casOnly(saved())}>
                          {(name) => <p class="hint">{t("flow.casOnlyRow", { name: name() })}</p>}
                        </Show>
                        <Show when={saved().status === "echo" && saved().mode !== "exact"}>
                          <p class="hint">{t("cas.echo")}</p>
                        </Show>
                        <Show when={saved().error}>
                          {(e) => (
                            <p class="error" role="status">
                              {errorText(e())}
                            </p>
                          )}
                        </Show>
                        <div class="cas-meta">
                          <span class="badge">{t(`cas.mode.${saved().mode}`)}</span>
                          <Show when={saved().status === "ok" || saved().shown}>
                            <label class="cas-show">
                              <input
                                type="checkbox"
                                checked={saved().shown}
                                onChange={(e) => {
                                  const box = e.currentTarget;
                                  const wanted = box.checked;
                                  // Boksen følger motoren, også når den sier nei.
                                  box.checked = saved().shown;
                                  void show(row, wanted);
                                }}
                              />
                              {t("cas.show")}
                              <span class="visually-hidden"> {t("cas.row", { row })}</span>
                            </label>
                          </Show>
                        </div>
                      </>
                    )}
                  </Show>
                </div>
                <Show when={slot()}>
                  <button
                    type="button"
                    class="icon-button"
                    aria-label={t("cas.delete", { row })}
                    title={t("cas.delete", { row })}
                    onClick={() => void remove(row)}
                  >
                    <Icon name="close" />
                  </button>
                </Show>
              </li>
            );
          }}
        </Index>
      </ol>
      <p class="hint cas-keys">{t("cas.keys")}</p>
      <Show when={substituting()}>
        <SubstituteDialog onApply={substitute} onCancel={() => setSubstituting(undefined)} />
      </Show>
    </div>
  );
}
