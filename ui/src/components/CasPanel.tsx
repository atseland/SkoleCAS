// CAS-visningen: nummererte rader med hver sin inntasting og sitt svar. `$n` følger svaret på rad
// n, `#n` kopierer det. Alt regnes ut i Rust.
import { createEffect, createSignal, Index, on, Show } from "solid-js";
import { api, type CasMode, type Interpretation } from "../api";
import { documentEpoch, onNewDocument } from "../documentScope";
import { errorText, t, type Key } from "../i18n";
import { insert } from "../keyboard";
import { rowLines } from "../lists";
import { setTool, tool } from "../layout";
import { casRows, change, fail } from "../state";
import "../styles/cas.css";
import { inform } from "../toast";
import { announce, speak } from "../a11y";
import Clip from "./Clip";
import Formula from "./Formula";
import ContextMenu, { type MenuItem } from "./ContextMenu";
import Komponist from "./Komponist";
import InputError, { type SourcedFailure } from "./InputError";
import ResultLines from "./ResultLines";
import SubstituteDialog from "./CasSubstituteDialog";
import { serial } from "../queue";
import { createSlidersKey } from "../sliders";
import Note from "./Note";

/** Knappene som står framme under en rad; resten ligger under «Flere». */
const PRIMARY: CasMode[] = ["solve", "factor", "integral"];
const MORE: CasMode[] = ["exact", "numeric", "keep", "nSolve", "expand", "derivative"];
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
  const [more, setMore] = createSignal<{ x: number; y: number; row: number }>();
  const [reading, setReading] = createSignal<{ x: number; y: number; row: number }>();
  /** Utregningene kjøres i rekkefølge, så en Enter som kommer tett ikke går tapt. */
  const evaluations = serial();

  const count = () => casRows().length;
  const current = () => Math.min(active() ?? count() + 1, count() + 1);
  const text = (row: number) => drafts()[row] ?? casRows()[row - 1]?.input ?? "";
  const changed = (row: number) => {
    const draft = drafts()[row];
    return draft !== undefined && draft !== (casRows()[row - 1]?.input ?? "");
  };

  function focusRow(row: number) {
    const at = Math.max(1, Math.min(row, count() + 1));
    setActive(at);
    list.parentElement?.querySelector<HTMLInputElement>(`[data-cas-row="${at}"]`)?.focus();
  }

  // Lager et verktøy i grafikken nye rader, flyttes utkastet på den tomme raden nederst ned
  // forbi dem, så det ikke står over (og senere erstatter) figurraden. Egne utregninger
  // (`evaluating`) styrer utkastene selv.
  let evaluating = 0;
  createEffect(
    on(
      count,
      (now, before) => {
        if (before === undefined || now <= before || evaluating > 0) return;
        const pending = drafts()[before + 1];
        if (pending === undefined) return;
        setDrafts((all) => {
          const rest = { ...all, [now + 1]: pending };
          delete rest[before + 1];
          return rest;
        });
        if (active() === before + 1) setActive(now + 1);
      },
      { defer: true },
    ),
  );

  function setDraft(row: number, value: string | undefined) {
    setDrafts((all) => {
      const next = { ...all };
      if (value === undefined) delete next[row];
      else next[row] = value;
      return next;
    });
    if (error()?.row === row) setError(undefined);
  }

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

  /**
   * Neste steg på en rad: svaret føres videre i en ny rad (`$n`), og den blir den aktive. Et uferdig
   * utkast i komponisten flyttes ett hakk ned, så det ikke havner på den nye raden.
   */
  function next(from: number, mode: CasMode) {
    const row = count() + 1;
    const source = mode === "solve" ? `$${from} = 0` : `$${from}`;
    const pending = drafts()[row];
    const held = pending !== undefined && pending.trim() !== "";
    if (held) {
      setDrafts((all) => {
        const rest = { ...all, [row + 1]: pending };
        delete rest[row];
        return rest;
      });
    }
    setActive(row);
    const born = documentEpoch();
    void evaluations(async () => {
      if (born !== documentEpoch()) return;
      await evaluate(row, source, mode, false);
      // Feilet raden, får utkastet plassen tilbake, og feilen sies i en beskjed.
      if (born !== documentEpoch() || !held || count() >= row) return;
      const failed = error();
      setError(undefined);
      setDrafts((all) => {
        const rest = { ...all, [row]: pending };
        delete rest[row + 1];
        return rest;
      });
      if (failed) inform(() => errorText(failed), "error");
    }).catch(fail);
  }

  async function evaluate(row: number, source: string, mode: CasMode, advance: boolean) {
    const born = documentEpoch();
    evaluating++;
    const result = await change(api.casEval(row, source, mode)).finally(() => evaluating--);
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
      const { output, error, fromFigure } = result.row;
      // Navnene fra figuren leses opp sammen med svaret; ellers høres bare tallet.
      const explained = fromFigure ? `. ${errorText(fromFigure)}` : "";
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

  async function flip(row: number) {
    const result = await change(api.casFlip(row));
    if (result?.status === "error") setError({ ...result, source: text(row), row });
    else setError(undefined);
  }

  /** Velg hvordan raden leses; inntastingen står som den er. */
  async function interpret(row: number, choice: Interpretation | undefined) {
    const result = await change(api.casInterpret(row, choice));
    if (result?.status === "error") setError({ ...result, source: text(row), row });
    else setError(undefined);
  }

  const readingItems = (row: number): MenuItem[] => {
    const now = casRows()[row - 1]?.interpretation?.reading;
    return (["definition", "equation"] as const).map((choice) => ({
      label: t(choice === "definition" ? "cas.tag.definition" : "cas.tag.equation"),
      checked: now === choice,
      run: () => void interpret(row, choice),
    }));
  };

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

  const composer = () => count() + 1;
  const composerFailure = () => (error()?.row === composer() ? error() : undefined);
  const modeLabel = (mode: CasMode) => t(`cas.mode.${mode}` as Key);

  /** «Neste steg»-knappene. Under en rad fører de svaret videre; under inntastingen virker de på det som er skrevet. */
  function NextSteps(props: { row: number; saved: boolean }) {
    const label = (mode: CasMode) => (props.saved && mode === "solve" ? t("cas.next.solve") : modeLabel(mode));
    const go = (mode: CasMode) => (props.saved ? next(props.row, mode) : run(props.row, mode, false));
    return (
      <div
        class="nestesteg"
        role="group"
        aria-label={t("cas.next", { row: props.row })}
        // Markøren blir stående i raden når en knapp klikkes.
        onPointerDown={(e) => e.preventDefault()}
        onMouseDown={(e) => e.preventDefault()}
      >
        <Index each={PRIMARY}>
          {(mode) => (
            <button type="button" class="tekstknapp kant" onClick={() => go(mode())}>
              {label(mode())}
            </button>
          )}
        </Index>
        <button
          type="button"
          class="tekstknapp"
          aria-haspopup="menu"
          aria-expanded={more()?.row === props.row}
          onClick={(e) => {
            const box = e.currentTarget.getBoundingClientRect();
            setMore({ x: box.left, y: box.bottom + 4, row: props.row });
          }}
        >
          {t("cas.more")}
          <svg class="ik ik-s" viewBox="0 0 24 24" aria-hidden="true">
            <path d="m6 9 6 6 6-6" />
          </svg>
        </button>
      </div>
    );
  }

  const moreItems = (row: number): MenuItem[] => {
    const saved = row <= count();
    const go = (mode: CasMode) => (saved ? next(row, mode) : run(row, mode, false));
    return [
      ...MORE.map((mode) => ({ label: modeLabel(mode), run: () => go(mode) })),
      { label: t("cas.mode.substitute"), run: () => setSubstituting(row) },
      ...(saved ? [{ label: t("cas.delete", { row }), run: () => void remove(row) }] : []),
    ];
  };

  return (
    <div class="panel-body cas-panel">
      <ol ref={list} class="cas-rows liste" aria-label={t("cas.rows")}>
        <Index each={casRows()}>
          {(slot, index) => {
            const row = index + 1;
            const failure = () => (error()?.row === row ? error() : undefined);
            return (
              <li class="cas-row casrad" classList={{ selected: current() === row, "er-aktiv": current() === row }}>
                <div class="cas-left">
                  <button
                    type="button"
                    class="cas-number nr"
                    aria-label={t("cas.reference", { row })}
                    title={t("cas.referenceHelp", { row })}
                    onPointerDown={(e) => e.preventDefault()}
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={(e) => reference(row, e.shiftKey)}
                  >
                    {row}
                  </button>
                  <Show
                    when={
                      slot() && !changed(row) && (slot().status === "ok" || slot().shown) && !slot().numberOnly
                    }
                  >
                    <button
                      type="button"
                      class="ikonknapp cas-eye"
                      classList={{ vist: slot().shown }}
                      aria-pressed={slot().shown}
                      aria-label={`${t("cas.show")} ${t("cas.row", { row })}`}
                      title={t("cas.show")}
                      onPointerDown={(e) => e.preventDefault()}
                      onMouseDown={(e) => e.preventDefault()}
                      onKeyDown={(event) => createSlidersKey(event, failure(), () => void show(row, true, true))}
                      onClick={() => void show(row, !slot().shown)}
                    >
                      <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z" />
                        <circle cx="12" cy="12" r="3" />
                        <Show when={!slot().shown}>
                          <path d="M4 20 20 4" />
                        </Show>
                      </svg>
                    </button>
                  </Show>
                </div>
                <div class="row-body">
                  <form
                    onSubmit={(event) => {
                      event.preventDefault();
                      run(row, enterMode(row), true);
                    }}
                  >
                    <Show when={slot()?.figure && !changed(row)}>
                      <span class="cas-dot" aria-hidden="true" />
                    </Show>
                    <input
                      data-complete="cas"
                      role="combobox"
                      aria-autocomplete="list"
                      aria-expanded="false"
                      aria-controls="completions"
                      data-math
                      data-cas-row={row}
                      type="text"
                      class="inn cas-input"
                      value={text(row)}
                      onInput={(e) => setDraft(row, e.currentTarget.value)}
                      onFocus={() => setActive(row)}
                      onKeyDown={(event) => keys(event, row)}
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
                  <Show when={changed(row) && !failure()}>
                    <p class="hint">{t("cas.pending")}</p>
                  </Show>
                  <Show when={!changed(row) && slot()}>
                    <Show when={!slot().figure || slot().result.length > 0}>
                    <div class="svar">
                      {/* Et likningssett vises med klamme, én likning per linje. */}
                      <Show when={slot().inputDisplay}>
                        {(latex) => (
                          <div class="cas-input-set">
                            <Formula latex={latex()} text={slot().input} />
                          </div>
                        )}
                      </Show>
                      <Show when={slot().result.length > 0}>
                        <Clip>
                          <output class="mat">
                            <ResultLines lines={rowLines(slot())} />
                          </output>
                        </Clip>
                      </Show>
                      {/* Hvordan inntastingen ble tolket; står i DOM-rekkefølge etter svaret. En figurrad
                          svarer med likningen sin og er verken definisjon eller likning. */}
                      <Show when={!slot().figure}>
                      <Show
                        when={slot().interpretation}
                        fallback={
                          <Show when={slot().defines || slot().equation}>
                            <span class="cas-tag" classList={{ definisjon: !!slot().defines }}>
                              {slot().defines ? t("cas.tag.definition") : t("cas.tag.equation")}
                            </span>
                          </Show>
                        }
                      >
                        {(found) => (
                          <Show
                            when={found().reading !== "ask"}
                            fallback={<span class="cas-tag uklart">{t("cas.tag.unclear")}</span>}
                          >
                            <button
                              type="button"
                              class="cas-tag cas-tag-valg"
                              classList={{ definisjon: found().reading === "definition" }}
                              aria-haspopup="menu"
                              aria-expanded={reading()?.row === row}
                              aria-label={t("cas.tag.change", {
                                tag: t(
                                  found().reading === "definition"
                                    ? "cas.tag.definition"
                                    : "cas.tag.equation",
                                ),
                              })}
                              onPointerDown={(e) => e.preventDefault()}
                              onMouseDown={(e) => e.preventDefault()}
                              onClick={(e) => {
                                const box = e.currentTarget.getBoundingClientRect();
                                setReading({ x: box.left, y: box.bottom + 4, row });
                              }}
                            >
                              {found().reading === "definition"
                                ? t("cas.tag.definition")
                                : t("cas.tag.equation")}
                              <svg class="ik ik-s" viewBox="0 0 24 24" aria-hidden="true">
                                <path d="m6 9 6 6 6-6" />
                              </svg>
                            </button>
                          </Show>
                        )}
                      </Show>
                      </Show>
                      {/* Bytter svaret i denne raden mellom eksakt form og desimalform. */}
                      <Show when={slot().alternate}>
                        <button
                          type="button"
                          class="ikonknapp cas-flip"
                          aria-label={t("cas.flip", { row })}
                          title={t("cas.flip", { row })}
                          onPointerDown={(e) => e.preventDefault()}
                          onMouseDown={(e) => e.preventDefault()}
                          onClick={() => void flip(row)}
                        >
                          <svg class="ik cas-flip-ik" viewBox="0 0 44 18" aria-hidden="true">
                            <path d="M10 4.5C8.5 2 2 2 2 5.5S10 8.5 10 12.5 3.5 17 1.5 14" />
                            <path d="M15 7h14M15 11h14M17.5 4.5 14.5 9l3 4.5M26.5 4.5l3 4.5-3 4.5" />
                            <path d="M32 1.5v15h4a7.5 7.5 0 0 0 0-15z" />
                          </svg>
                        </button>
                      </Show>
                    </div>
                    </Show>
                    <Show when={slot().interpretation?.reading === "ask"}>
                      <div
                        class="cas-ask"
                        role="group"
                        aria-label={t("cas.ask.label")}
                        onPointerDown={(e) => e.preventDefault()}
                        onMouseDown={(e) => e.preventDefault()}
                      >
                        <span class="hint">{t("cas.ask.label")}</span>
                        <button
                          type="button"
                          class="tekstknapp kant"
                          onClick={() => void interpret(row, "definition")}
                        >
                          {t("cas.ask.define", { text: slot().input.trim() })}
                        </button>
                        <button
                          type="button"
                          class="tekstknapp kant"
                          onClick={() => void interpret(row, "equation")}
                        >
                          {t("cas.ask.equation", { variable: slot().interpretation!.variable })}
                        </button>
                      </div>
                    </Show>
                    <Show when={slot().fromFigure}>
                      {(figure) => <Note class="hint cas-figure" note={figure()} />}
                    </Show>
                    <Show when={slot().newPoints}>
                      {(points) => <Note class="hint cas-figure cas-new-points" note={points()} />}
                    </Show>
                    <Show when={slot().error}>
                      {(e) => (
                        <p class="error" role="status">
                          {errorText(e())}
                        </p>
                      )}
                    </Show>
                    <Show when={current() === row && slot().status === "ok"}>
                      <NextSteps row={row} saved />
                    </Show>
                  </Show>
                </div>
                <div class="cas-side">
                  {/* Slett er synlig på alle lagrede rader (brukerens valg 2026-12-08, etter lærerinnspill). */}
                  <Show when={slot()}>
                    <button
                      type="button"
                      class="ikonknapp"
                      aria-label={t("cas.delete", { row })}
                      title={t("cas.delete", { row })}
                      onPointerDown={(e) => e.preventDefault()}
                      onMouseDown={(e) => e.preventDefault()}
                      onClick={() => void remove(row)}
                    >
                      <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M6 6l12 12M18 6 6 18" />
                      </svg>
                    </button>
                  </Show>
                </div>
              </li>
            );
          }}
        </Index>
      </ol>
      <p id="cas-keys" class="cas-keys visually-hidden">
        {t("cas.keys")} · {t("cas.keys.solve")}
      </p>
      <Komponist
        label={t("cas.label", { row: composer() })}
        id="cas-ny"
        complete="cas"
        name={t("cas.input", { row: composer() })}
        placeholder={t("cas.placeholder")}
        value={text(composer())}
        onInput={(value) => setDraft(composer(), value)}
        onSubmit={() => run(composer(), enterMode(composer()), true)}
        send={t("cas.send")}
        onKeyDown={(event) => keys(event, composer())}
        onFocus={() => setActive(composer())}
        invalid={composerFailure() !== undefined}
        describedBy={composerFailure() ? `cas-error-${composer()}` : "cas-keys"}
        rowNumber={composer()}
      >
        <Show when={current() === composer() && text(composer()).trim() !== ""}>
          <NextSteps row={composer()} saved={false} />
        </Show>
        <Show when={composerFailure()}>
          {(e) => (
            <InputError
              error={e()}
              id={`cas-error-${composer()}`}
              onCreateSliders={() => void show(composer(), true, true)}
            />
          )}
        </Show>
      </Komponist>
      <Show when={more()}>
        {(at) => (
          <ContextMenu
            x={at().x}
            y={at().y}
            label={t("cas.more")}
            items={moreItems(at().row)}
            onClose={() => setMore(undefined)}
          />
        )}
      </Show>
      <Show when={reading()}>
        {(at) => (
          <ContextMenu
            x={at().x}
            y={at().y}
            label={t("cas.tag.menu")}
            items={readingItems(at().row)}
            onClose={() => setReading(undefined)}
          />
        )}
      </Show>
      <Show when={substituting()}>
        <SubstituteDialog onApply={substitute} onCancel={() => setSubstituting(undefined)} />
      </Show>
    </div>
  );
}
