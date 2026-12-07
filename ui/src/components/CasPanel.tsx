// CAS-visningen: nummererte rader med hver sin inntasting og sitt svar. `$n` følger svaret på rad
// n, `#n` kopierer det. Alt regnes ut i Rust.
import { createEffect, createSignal, For, Index, Show } from "solid-js";
import { api, type CasMode, type CasRow } from "../api";
import { documentEpoch, onNewDocument } from "../documentScope";
import { arrowNav } from "../focus";
import { errorText, t } from "../i18n";
import { insert } from "../keyboard";
import { rowLines } from "../lists";
import { app, setApp, setTool, tool } from "../layout";
import { casRows, change, fail, objects } from "../state";
import "../styles/cas.css";
import { inform } from "../toast";
import { announce, speak } from "../a11y";
import Clip from "./Clip";
import Formula from "./Formula";
import Icon from "./Icon";
import InputError, { type SourcedFailure } from "./InputError";
import ResultLines from "./ResultLines";
import SubstituteDialog from "./CasSubstituteDialog";
import { serial } from "../queue";
import { createSlidersKey } from "../sliders";
import Note from "./Note";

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

type RowFailure = SourcedFailure & { row: number };

// Uferdige inntastinger overlever bytte av delapp.
const [drafts, setDrafts] = createSignal<Record<number, string>>({});
// Utkastene viser til radene i dokumentet.
onNewDocument(() => setDrafts({}));

export default function CasPanel() {
  let list!: HTMLOListElement;
  const [active, setActive] = createSignal<number>();
  const [error, setError] = createSignal<RowFailure>();
  const [substituting, setSubstituting] = createSignal<number>();
  /** Utregningene kjøres i rekkefølge, så en Enter som kommer tett ikke går tapt. */
  const evaluations = serial();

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
    void evaluations(() =>
      born === documentEpoch() ? evaluate(row, source, mode, advance) : undefined,
    ).catch(fail);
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
    // Svaret leses opp; feil har sin egen varsling.
    if (result.status === "ok") {
      const { output, error, note, fromFigure } = result.row;
      // Navnene fra figuren leses opp sammen med svaret; ellers høres bare tallet.
      const explained =
        (fromFigure ? `. ${errorText(fromFigure)}` : "") + (note ? `. ${errorText(note)}` : "");
      if (output) announce(`${t("a11y.row", { row })}: ${await speak(output.text)}${explained}`);
      else if (error) announce(`${t("a11y.row", { row })}: ${errorText(error)}`);
    }
  }

  function keys(event: KeyboardEvent, row: number) {
    if (event.isComposing) return;
    if (createSlidersKey(event, error()?.row === row ? error() : undefined, () => void show(row, true, true))) {
      return;
    }
    if (event.key === "Enter") {
      const mode = event.ctrlKey || event.metaKey ? "numeric" : event.altKey ? "keep" : undefined;
      run(row, mode ?? enterMode(row), true);
    } else if (event.key === "ArrowUp") focusRow(row - 1);
    else if (event.key === "ArrowDown") focusRow(row + 1);
    else if (event.key === "Escape" && casRows()[row - 1] && changed(row)) discard(row);
    else return;
    event.preventDefault();
  }

  // Escape tar tilbake den lagrede raden; det forkastede kan hentes igjen. Den nye
  // raden nederst har ingenting å gå tilbake til, og beholder teksten.
  function discard(row: number) {
    const draft = drafts()[row]!;
    const saved = casRows()[row - 1]?.input;
    setDraft(row, undefined);
    inform(() => t("flow.casDiscarded", { row }), "info", {
      action: {
        label: () => t("flow.undo"),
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

  async function show(row: number, shown: boolean, createSliders = false) {
    const result = await change(api.casShow(row, shown, createSliders));
    if (result?.status === "error") setError({ ...result, source: text(row), row });
    else setError(undefined);
  }

  function substitute(variable: string, value: string) {
    const row = substituting()!;
    setSubstituting(undefined);
    const born = documentEpoch();
    api.casSubstitution(row, text(row), variable, value).then((found) => {
      if (born !== documentEpoch()) return;
      if (!found) return focusRow(row);
      setDraft(found.row, found.source);
      run(found.row, "exact", false);
    }, fail);
  }

  // Verktøyet «Sett inn» i verktøylista åpner dialogen for den valgte raden.
  createEffect(() => {
    if (tool() !== "substitute") return;
    setTool("move");
    setSubstituting(current());
  });

  return (
    <div class="panel-body cas-panel">
      {/* Panelet kan også hentes fram i de andre delappene; da sies det hva det er. */}
      <Show when={app() !== "cas"}>
        <p class="cas-shared">
          <span>{t("layout.casShared")}</span>
          <button type="button" class="chip" onClick={() => setApp("cas")}>
            {t("layout.openCasApp")}
          </button>
        </p>
      </Show>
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
                  <Show when={failure()}>
                    {(e) => (
                      <InputError
                        error={e()}
                        id={`cas-error-${row}`}
                        onCreateSliders={() => void show(row, true, true)}
                      />
                    )}
                  </Show>
                  <Show when={changed(row) && slot() && !failure()}>
                    <p class="hint">{t("cas.pending")}</p>
                  </Show>
                  <Show when={!changed(row) && slot()}>
                    {(saved) => (
                      <>
                        {/* Et likningssett vises med klamme, én likning per linje. */}
                        <Show when={saved().inputDisplay}>
                          {(latex) => (
                            <div class="cas-input-set">
                              <Formula latex={latex()} text={saved().input} />
                            </div>
                          )}
                        </Show>
                        <Show when={saved().result.length > 0}>
                          <Clip>
                            <output>
                              <ResultLines lines={rowLines(saved())} />
                            </output>
                          </Clip>
                        </Show>
                        <Show when={saved().fromFigure}>
                          {(figure) => <Note class="hint cas-figure" note={figure()} />}
                        </Show>
                        <Show when={saved().note}>
                          {(note) => <Note class="hint" note={note()} />}
                        </Show>
                        {/* Definisjoner står ikke i algebrafeltet av seg selv. */}
                        <Show when={casOnly(saved())}>
                          {(name) => <p class="hint">{t("flow.casOnlyRow", { name: name() })}</p>}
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
                                onKeyDown={(event) =>
                                  createSlidersKey(event, failure(), () => void show(row, true, true))
                                }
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
      <p class="hint cas-keys">
        {t("cas.keys")} · {t("cas.keys.solve")}
      </p>
      <Show when={substituting()}>
        <SubstituteDialog onApply={substitute} onCancel={() => setSubstituting(undefined)} />
      </Show>
    </div>
  );
}
