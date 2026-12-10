// Regresjon i CAS-panelet (docs/regresjon.md): en x/y-tabell som skriver raden `data := {…}`,
// modellene med forklaringsgrad, og «Bruk modellen», som skriver `g(x) := RegLin(data)`. Visningen
// eier ingen data; alt står i CAS-radene og hentes fra motoren.
import { createEffect, createSignal, For, Index, onCleanup, Show } from "solid-js";
import { leavingDocument, onPendingEdits } from "../documentScope";
import { fitPoints } from "../dataView";
import { errorText, t, type Key } from "../i18n";
import { newest, serial } from "../queue";
import {
  REGRESSION_MODELS,
  dataset,
  modelOptions,
  regressionApi,
  setDataset,
  setModelOptions,
  setSelectedPoint,
  setShownModel,
  selectedPoint,
  type ModelFit,
  type Point,
  type RegressionModel,
} from "../regression";
import type { ManualTable } from "../generated/dto";
import { change, fail, revision } from "../state";
import { inform } from "../toast";
import { createWording } from "../wording";
import "../styles/table.css";
import "../styles/regression.css";

const DEGREES = [2, 3, 4, 5, 6, 7];
const SUPERSCRIPT = "⁰¹²³⁴⁵⁶⁷⁸⁹";
/** De to formene av eksponentialmodellen; matematikk, så de oversettes ikke. */
const EXPONENTIAL = { base: "a·bˣ", natural: "a·eᵏˣ" };

/** Den generelle formen til modellen; matematikk, så den oversettes ikke. */
function formula(kind: RegressionModel, natural: boolean, degree: number): string {
  switch (kind) {
    case "proportional":
      return "y = kx";
    case "linear":
      return "y = ax + b";
    case "inverseProportional":
      return "y = k/x";
    case "polynomial":
      return degree === 2 ? "y = ax² + bx + c" : `y = ax${SUPERSCRIPT[degree]} + … + c`;
    case "power":
      return "y = a·xᵇ";
    case "exponential":
      return `y = ${natural ? EXPONENTIAL.natural : EXPONENTIAL.base}`;
    case "logarithmic":
      return "y = a + b·ln x";
    case "logistic":
      return "y = c / (1 + a·e⁻ᵇˣ)";
    case "sine":
      return "y = a·sin(bx + c) + d";
    case "custom":
      return "";
  }
}

/** Merket for modeller uten konstantledd (Q13). */
const NO_CONSTANT: Partial<Record<RegressionModel, Key>> = {
  proportional: "regression.origin",
  inverseProportional: "regression.noConstant",
};

/** Tallet slik motoren leser et felt: komma er desimaltegn. `NaN` for alt annet enn et rent tall. */
const plain = (text: string) => (text.trim() === "" ? NaN : Number(text.trim().replace(",", ".")));
const complete = (p: Point) => p[0].trim() !== "" && p[1].trim() !== "";
const blank = (p: Point) => p[0].trim() === "" && p[1].trim() === "";
/** Alltid en tom rad nederst å skrive i. */
const padded = (rows: Point[]): Point[] => (rows.length && blank(rows[rows.length - 1]) ? rows : [...rows, ["", ""]]);
/** Samme tall, skrevet på hver sin måte (`2,50` og `2.5`)? */
const sameNumbers = (a: Point[], b: Point[]) =>
  a.length === b.length && a.every((p, i) => p.every((v, j) => plain(v) === plain(b[i][j])));

/** Et utklipp med to kolonner (fra et regneark eller en tekst): én rad per linje. */
function pasted(text: string): Point[] | undefined {
  const lines = text.split(/\r?\n/).filter((l) => l.trim() !== "");
  const cells = lines.map((line) => {
    const parts = line.includes("\t") ? line.split("\t") : line.includes(";") ? line.split(";") : line.trim().split(/\s+/);
    return parts.map((p) => p.trim());
  });
  if (!cells.some((c) => c.length >= 2) && lines.length < 2) return undefined;
  return cells.map((c): Point => [c[0] ?? "", c[1] ?? ""]);
}

export default function RegressionPanel() {
  let body!: HTMLTableSectionElement;
  const [lists, setLists] = createSignal<ManualTable[]>([]);
  const [rows, setRows] = createSignal<Point[]>([["", ""]]);
  const [problem, setProblem] = createWording();
  const [models, setModels] = createSignal<ModelFit[]>([]);
  const [chosen, setChosen] = createSignal<RegressionModel>();
  const [pointed, setPointed] = createSignal<RegressionModel>();
  /** Radene slik de sist stod i dokumentet, så egne halvferdige rader ikke overskrives. */
  let synced: Point[] = [];
  const saves = serial();
  let timer: ReturnType<typeof setTimeout> | undefined;
  // Det som står i tabellen, sendes før oppgave- eller dokumentbytte, lagring og lukking, også det
  // som venter på tidtakeren.
  onCleanup(
    onPendingEdits(() => {
      if (timer !== undefined) commit();
      return saves.settled();
    }),
  );

  const fitOf = (kind: RegressionModel) => models().find((m) => m.kind === kind);
  const usable = (kind: RegressionModel) => fitOf(kind)?.rSquared != null;

  // Modellen eleven peker på, ellers den som er valgt, tegnes stiplet.
  createEffect(() => setShownModel(pointed() ?? (chosen() && usable(chosen()!) ? chosen() : undefined)));
  onCleanup(() => {
    setShownModel(undefined);
    setSelectedPoint(undefined);
  });

  function show(list: ManualTable | undefined) {
    const next = list?.rows ?? [];
    const mine = rows().filter(complete);
    if (sameNumbers(next, synced) || sameNumbers(next, mine)) {
      synced = next;
      return;
    }
    synced = next;
    const unfinished = list ? rows().filter((p) => !complete(p) && !blank(p)) : [];
    setRows(padded([...next, ...unfinished]));
  }

  createEffect(() => {
    revision();
    const id = dataset();
    void saves
      .settled()
      .then(() => regressionApi.datasets())
      .then((found) => {
        setLists(found);
        if (id !== dataset()) return;
        const list = found.find((l) => l.id === id);
        // Raden er slettet eller angret bort.
        if (id !== null && !list) {
          setDataset(null);
          synced = [];
          return setRows([["", ""]]);
        }
        if (list) show(list);
      })
      .catch(fail);
  });

  const ask = newest();
  createEffect(() => {
    revision();
    const id = dataset();
    const options = modelOptions();
    const current = ask();
    if (id === null) return setModels([]);
    regressionApi
      .models(id, options)
      .then((reply) => {
        if (!current()) return;
        setModels(reply.status === "ok" ? reply.models : []);
      })
      .catch(fail);
  });

  /**
   * Send de ferdige radene til datasettet som vises. Grafen legges rundt punktene når de endres;
   * det gjøres utenfor køen, for utsnittet venter til grafikken er tegnet.
   */
  function commit() {
    clearTimeout(timer);
    timer = undefined;
    const ready = rows().filter(complete);
    void saves(async () => {
      if (dataset() === null && ready.length === 0) return;
      if (dataset() !== null && sameNumbers(ready, synced)) return;
      const reply = await regressionApi.setData(dataset(), ready);
      const { error } = reply;
      setProblem(error ? () => errorText(error) : undefined);
      if (error) return;
      synced = ready;
      setDataset(reply.id);
      await change(Promise.resolve());
      const points = ready.map((p): [number, number] => [plain(p[0]), plain(p[1])]);
      if (points.length > 0 && points.every((p) => p.every(Number.isFinite))) void fitPoints(points).catch(fail);
    }).catch(fail);
  }
  /** Punktene tegnes mens eleven skriver, når feltene er rene tall; ellers når feltet forlates. */
  function soon() {
    clearTimeout(timer);
    const typed = rows().filter(complete);
    if (!typed.every((p) => p.every((v) => Number.isFinite(plain(v))))) return;
    timer = setTimeout(commit, 300);
  }
  onCleanup(() => timer !== undefined && commit());

  function setField(row: number, column: 0 | 1, value: string) {
    const next = rows().map((p): Point => [p[0], p[1]]);
    next[row][column] = value;
    setRows(padded(next));
    soon();
  }

  function remove(row: number) {
    setRows(padded(rows().filter((_, i) => i !== row)));
    setSelectedPoint(undefined);
    commit();
  }

  function focusField(row: number, column: number) {
    body.rows[row]?.querySelectorAll("input")[column]?.focus();
  }

  /** Kolonnen Tab startet i: Enter går dit på neste rad, som i et regneark. */
  let tabbedFrom: number | undefined;
  function keys(event: KeyboardEvent, row: number, column: 0 | 1) {
    if (event.key === "Tab" && !event.shiftKey && column === 0) tabbedFrom ??= column;
    const step = { Enter: 1, ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    if (event.key === "Enter") commit();
    const to = event.key === "Enter" ? (tabbedFrom ?? column) : column;
    tabbedFrom = undefined;
    // Rad lagt til nederst finnes først etter neste tegning.
    queueMicrotask(() => focusField(row + step, to));
  }

  function paste(event: ClipboardEvent, row: number, column: 0 | 1) {
    const found = pasted(event.clipboardData?.getData("text/plain") ?? "");
    if (!found) return;
    event.preventDefault();
    const next = rows().map((p): Point => [p[0], p[1]]);
    found.forEach((p, i) => {
      const at = row + i;
      while (next.length <= at) next.push(["", ""]);
      // Limes det inn i y-kolonnen, er bare første verdi i hver linje med.
      if (column === 1) next[at][1] = p[0];
      else next[at] = [p[0], p[1] || next[at][1]];
    });
    setRows(padded(next));
    commit();
  }

  /** Raden i tabellen sin plass i datalisten, når raden er ferdig utfylt. */
  function pointIndex(row: number) {
    const all = rows();
    if (!complete(all[row])) return undefined;
    return all.slice(0, row).filter(complete).length;
  }

  /**
   * Vis datasettet `id`, eller en tom tabell. Det som står i tabellen, sendes først til datasettet
   * det hører til; byttet står i køen etter det, så ingen rader havner i feil datasett.
   */
  function choose(id: number | null) {
    commit();
    void saves(() => {
      synced = [];
      setRows([["", ""]]);
      setProblem();
      setChosen(undefined);
      setSelectedPoint(undefined);
      setDataset(id);
    }).catch(fail);
  }

  function apply() {
    const kind = chosen();
    if (!kind) return;
    commit();
    void saves(async () => {
      const id = dataset();
      if (id === null) return;
      const result = await change(regressionApi.apply(id, kind, modelOptions()));
      if (!result) return;
      if (result.status === "error") return setProblem(() => errorText(result));
      setProblem();
      inform(() => t("regression.applied", { row: result.row.input }), "info");
    }).catch(fail);
  }

  const options = () => modelOptions();
  const setOption = (patch: Partial<ReturnType<typeof modelOptions>>) => setModelOptions({ ...options(), ...patch });

  return (
    <div class="panel-body table-panel regression-panel">
      <div class="regression-head">
        <Show when={lists().length > 0}>
          <label class="table-list">
            {t("regression.data")}
            <select
              value={dataset() ?? ""}
              disabled={leavingDocument()}
              onChange={(e) => choose(e.currentTarget.value ? Number(e.currentTarget.value) : null)}
            >
              <Show when={dataset() === null}>
                <option value="" selected>
                  {t("table.newList")}
                </option>
              </Show>
              <For each={lists()}>
                {(l) => (
                  <option value={l.id} selected={dataset() === l.id}>
                    {l.name}
                  </option>
                )}
              </For>
            </select>
          </label>
        </Show>
        <Show when={dataset() !== null}>
          <button type="button" class="tekstknapp kant" disabled={leavingDocument()} onClick={() => choose(null)}>
            {t("regression.new")}
          </button>
        </Show>
      </div>
      <Show when={problem()}>
        <p class="error" role="alert">
          {problem()}
        </p>
      </Show>
      <div class="table-scroll regression-table">
        <table class="value-table points" aria-label={t("regression.points")}>
          <thead>
            <tr>
              <th scope="col">x</th>
              <th scope="col">y</th>
              <th />
            </tr>
          </thead>
          <tbody
            ref={body}
            onFocusOut={(e) => {
              if (!body.contains(e.relatedTarget as Node | null)) setSelectedPoint(undefined);
            }}
          >
            <Index each={rows()}>
              {(point, row) => (
                <tr classList={{ selected: selectedPoint() !== undefined && selectedPoint() === pointIndex(row) }}>
                  <Index each={point()}>
                    {(value, column) => (
                      <td>
                        <input
                          type="text"
                          inputmode="decimal"
                          aria-label={t(column === 0 ? "table.x" : "table.y", { row: row + 1 })}
                          value={value()}
                          readOnly={leavingDocument()}
                          onFocus={() => setSelectedPoint(pointIndex(row))}
                          onInput={(e) => setField(row, column as 0 | 1, e.currentTarget.value)}
                          onChange={commit}
                          onKeyDown={(e) => keys(e, row, column as 0 | 1)}
                          onPaste={(e) => paste(e, row, column as 0 | 1)}
                        />
                      </td>
                    )}
                  </Index>
                  <td>
                    <Show when={!blank(point())}>
                      <button
                        type="button"
                        class="icon-button"
                        tabindex="-1"
                        aria-label={t("table.removeRow", { row: row + 1 })}
                        onClick={() => remove(row)}
                      >
                        ×
                      </button>
                    </Show>
                  </td>
                </tr>
              )}
            </Index>
          </tbody>
        </table>
      </div>
      <Show when={dataset() !== null}>
        <fieldset class="regression-models">
          <legend>{t("regression.models")}</legend>
          <For each={REGRESSION_MODELS}>
            {(kind) => {
              const fit = () => fitOf(kind);
              const mark = NO_CONSTANT[kind];
              return (
                <div
                  class="regression-model"
                  classList={{ unavailable: !!fit()?.error, chosen: chosen() === kind }}
                  data-model={kind}
                  onPointerEnter={() => usable(kind) && setPointed(kind)}
                  onPointerLeave={() => setPointed(undefined)}
                >
                  <label class="model-choice">
                    <input
                      type="radio"
                      name="regression-model"
                      value={kind}
                      checked={chosen() === kind}
                      disabled={!usable(kind)}
                      onChange={() => setChosen(kind)}
                    />
                    <span class="model-name">{t(`regression.model.${kind}`)}</span>
                    <span class="mat">{formula(kind, options().natural, options().degree)}</span>
                    <Show when={mark}>{(key) => <span class="model-mark">{t(key())}</span>}</Show>
                    <Show when={fit()?.rSquared != null}>
                      <span class="model-r2">R² = {fit()!.rSquared!.toFixed(4)}</span>
                    </Show>
                  </label>
                  <Show when={kind === "polynomial"}>
                    <label class="model-option">
                      {t("regression.degree")}
                      <select
                        value={options().degree}
                        onChange={(e) => setOption({ degree: Number(e.currentTarget.value) })}
                      >
                        <For each={DEGREES}>{(d) => <option value={d}>{d}</option>}</For>
                      </select>
                    </label>
                  </Show>
                  <Show when={kind === "exponential"}>
                    <div class="model-option" role="group" aria-label={t("regression.form")}>
                      <button
                        type="button"
                        class="tekstknapp kant mat"
                        aria-pressed={!options().natural}
                        onClick={() => setOption({ natural: false })}
                      >
                        {EXPONENTIAL.base}
                      </button>
                      <button
                        type="button"
                        class="tekstknapp kant mat"
                        aria-pressed={options().natural}
                        onClick={() => setOption({ natural: true })}
                      >
                        {EXPONENTIAL.natural}
                      </button>
                    </div>
                  </Show>
                  <Show when={kind === "custom"}>
                    <input
                      type="text"
                      class="field model-custom"
                      aria-label={t("regression.model.custom")}
                      placeholder={t("regression.customExample")}
                      value={options().custom}
                      readOnly={leavingDocument()}
                      onChange={(e) => setOption({ custom: e.currentTarget.value })}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") setOption({ custom: e.currentTarget.value });
                      }}
                    />
                  </Show>
                  <Show when={fit()?.error}>{(error) => <p class="hint model-why">{errorText(error())}</p>}</Show>
                </div>
              );
            }}
          </For>
        </fieldset>
        <div class="regression-actions">
          <button
            type="button"
            class="primary"
            disabled={!chosen() || !usable(chosen()!) || leavingDocument()}
            onClick={apply}
          >
            {t("regression.apply")}
          </button>
        </div>
      </Show>
    </div>
  );
}
