// Regresjon i CAS-panelet (docs/regresjon.md): en x/y-tabell som skriver raden `data := {…}`,
// modellene med forklaringsgrad, og «Bruk modellen», som skriver `g(x) := RegLin(data)`. Visningen
// eier ingen data; alt står i CAS-radene og hentes fra motoren.
import { createEffect, createSignal, flush, For, onCleanup, onSettled, Show } from "solid-js";
import { documentEpoch, leavingDocument, onPendingEdits } from "../documentScope";
import { fitPoints } from "../dataView";
import { errorText, t, type Key } from "../i18n";
import { newest, serial } from "../queue";
import {
  REGRESSION_MODELS,
  dataset,
  modelOptions,
  onRegressionClose,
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
import { EngineFailure } from "../transport";
import { createWording } from "../wording";
import { ariaBool } from "../aria";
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

/** R² med fire desimaler og punktum, som tall ellers i appen (brukerens valg 2026-12-03). */
const r2Text = (value: number) => value.toFixed(4);
/** R² ved modellen, eller at den ikke er definert (f.eks. når alle y er like). */
const r2Label = (value: number | null) =>
  value !== null ? `R² = ${r2Text(value)}` : t("regression.r2Undefined");

/**
 * Tallet slik motoren leser et felt: punktum er desimaltegn, og minustegnet kan være det
 * matematiske. `NaN` for alt annet enn et rent tall, også `2,5` og talluttrykk som `1/2`.
 */
const plain = (text: string) => (text.trim() === "" ? NaN : Number(text.trim().replace(/−/g, "-")));
/** Et tall med desimalkomma, slik et norsk regneark kopierer det (`1,5`, `−0,25`). */
const DECIMAL_COMMA = /^([−-]?\d+),(\d+)$/;
const complete = (p: Point) => p[0].trim() !== "" && p[1].trim() !== "";
const blank = (p: Point) => p[0].trim() === "" && p[1].trim() === "";
/** Alltid en tom rad nederst å skrive i. */
const padded = (rows: Point[]): Point[] =>
  rows.length && blank(rows[rows.length - 1]) ? rows : [...rows, ["", ""]];
/** Samme verdi: samme tall skrevet på hver sin måte (`2.50` og `2.5`), ellers samme tekst (`1/2`). */
function sameValue(a: string, b: string) {
  const [x, y] = [plain(a), plain(b)];
  return Number.isNaN(x) || Number.isNaN(y) ? a.trim() === b.trim() : x === y;
}
const sameNumbers = (a: Point[], b: Point[]) =>
  a.length === b.length && a.every((p, i) => p.every((v, j) => sameValue(v, b[i][j])));

/** En linje i et utklipp: x, og y når utklippet har to kolonner (`""` er en tom celle). */
type Clipped = [x: string, y: string | undefined];

/**
 * Et utklipp med to kolonner (fra et regneark eller en tekst): én rad per linje. `unreadable` er
 * linjene (fra 1) som ikke kan deles sikkert i x og y: flere enn to deler skilt bare med mellomrom,
 * som `1 234,5 6,7` med mellomrom som tusenskille.
 */
function pasted(text: string): { rows: Clipped[]; unreadable: number[] } | undefined {
  const lines = text.split(/\r?\n/).filter((l) => l.trim() !== "");
  const unreadable: number[] = [];
  const cells = lines.map((line, i) => {
    if (line.includes("\t")) return line.split("\t").map((p) => p.trim());
    if (line.includes(";")) return line.split(";").map((p) => p.trim());
    const parts = line.trim().split(/\s+/);
    if (parts.length > 2) unreadable.push(i + 1);
    return parts;
  });
  const twoColumns = cells.some((c) => c.length >= 2);
  if (!twoColumns && lines.length < 2) return undefined;
  return {
    rows: cells.map((c): Clipped => [c[0] ?? "", twoColumns ? (c[1] ?? "") : undefined]),
    unreadable,
  };
}

/** Svaret med modellene, og det det gjelder: datasettet, modellvalgene og dokumentets revisjon. */
interface Answered {
  key: string;
  models: ModelFit[];
}
const keyOf = (id: number | null, options: unknown, at: number) =>
  JSON.stringify([id, options, at]);

export default function RegressionPanel() {
  let body!: HTMLTableSectionElement;
  const [lists, setLists] = createSignal<ManualTable[]>([]);
  const [rows, setRows] = createSignal<Point[]>([["", ""]]);
  const [problem, setProblem] = createWording();
  const [answered, setAnswered] = createSignal<Answered>();
  const [chosen, setChosen] = createSignal<RegressionModel>();
  const [pointed, setPointed] = createSignal<RegressionModel>();
  /** Radene slik de sist stod i dokumentet, så egne halvferdige rader ikke overskrives. */
  let synced: Point[] = [];
  /** Øker når tabellen byttes til et annet datasett; det som ble sendt fra den forrige, gjelder ikke. */
  let table = 0;
  const saves = serial();
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** Panelet er lukket; svar som kommer etterpå, endrer ikke det visningen deler med grafikken. */
  let disposed = false;
  onCleanup(() => (disposed = true));

  // Fra før det som står i tabellen sendes, til et datasettbytte eller en lukking er ferdig, tar
  // tabellen ikke imot noe; det samme under et oppgave- eller dokumentbytte (`leavingDocument`).
  const [holds, setHolds] = createSignal(0);
  const locked = () => holds() > 0 || leavingDocument();
  async function holding<T>(work: () => Promise<T>): Promise<T> {
    setHolds((n) => n + 1);
    try {
      return await work();
    } finally {
      setHolds((n) => n - 1);
    }
  }

  // Det som står i tabellen, sendes før oppgave- eller dokumentbytte, lagring og lukking, også det
  // som ikke venter på tidtakeren. Avvises det, stopper handlingen som venter, og utkastet står.
  onSettled(() => {
    const stopWaiting = onPendingEdits(() => commit());
    const stopClosing = onRegressionClose(() => holding(() => commit()));
    return () => {
      stopWaiting();
      stopClosing();
    };
  });

  /** Svaret med modellene, også et foreldet; til hvilke modeller som kan velges og hvorfor ikke. */
  const latest = (kind: RegressionModel) => answered()?.models.find((m) => m.kind === kind);
  /** Svaret for data og modellvalg slik de er nå; `undefined` mens et nytt svar ventes. */
  const current = (kind: RegressionModel) =>
    answered()?.key === keyOf(dataset(), modelOptions(), revision()) ? latest(kind) : undefined;
  const usable = (kind: RegressionModel) => latest(kind)?.fitted === true;
  /** Den valgte modellen er tilpasset dataene og valgene slik de er nå. */
  const chosenFits = () => {
    const model = chosen();
    return model !== undefined && current(model)?.fitted === true;
  };

  // Modellen eleven peker på, ellers den som er valgt, tegnes stiplet.
  createEffect(
    () => {
      const model = chosen();
      return pointed() ?? (model && usable(model) ? model : undefined);
    },
    (model) => void setShownModel(model),
  );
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

  createEffect(
    () => {
      revision();
      return dataset();
    },
    (id) => {
      void saves
        .settled()
        .then(() => regressionApi.datasets())
        .then((found) => {
          if (disposed) return;
          setLists(found);
          if (id !== dataset()) return;
          const list = found.find((l) => l.id === id);
          // Raden er slettet eller angret bort.
          if (id !== null && !list) {
            setDataset(null);
            synced = [];
            setRows([["", ""]]);
            return;
          }
          if (list) show(list);
        })
        .catch(fail);
    },
  );

  const ask = newest();
  createEffect(
    () => ({ at: revision(), id: dataset(), options: modelOptions() }),
    ({ at, id, options }) => {
      const mine = ask();
      if (id === null) {
        setAnswered(undefined);
        return;
      }
      regressionApi
        .models(id, options)
        .then((reply) => {
          if (!mine() || disposed) return;
          setAnswered({
            key: keyOf(id, options, at),
            models: reply.status === "ok" ? reply.models : [],
          });
        })
        .catch(fail);
    },
  );

  /** En avvisning er alt vist ved tabellen; andre feil meldes. */
  const reported = (reason: unknown) => {
    if (!(reason instanceof EngineFailure)) fail(reason);
  };

  /**
   * Send de ferdige radene til datasettet som vises. Løses når motoren har dem, og feiler med
   * motorens feil når den avviser dem; da står utkastet og feilen i tabellen. Grafen legges rundt
   * punktene når de endres; det gjøres utenfor køen, for utsnittet venter til grafikken er tegnet.
   * `current` er radene som sist ble satt: den som nettopp har satt dem, sender dem med.
   */
  function commit(current = rows()): Promise<void> {
    clearTimeout(timer);
    timer = undefined;
    const ready = current.filter(complete);
    const from = table;
    const epoch = documentEpoch();
    return saves(async () => {
      if (from !== table) return;
      if (dataset() === null && ready.length === 0) return;
      if (dataset() !== null && sameNumbers(ready, synced)) return;
      const reply = await regressionApi.setData(dataset(), ready);
      const { error } = reply;
      if (error) {
        if (!disposed) setProblem(() => errorText(error));
        throw new EngineFailure(error);
      }
      // Dokumentet er endret uansett; det som deles med grafikken, endres bare av et åpent panel.
      if (disposed) {
        await change(Promise.resolve());
        return;
      }
      setProblem();
      synced = ready;
      setDataset(reply.id);
      await change(Promise.resolve());
      const points = ready.map((p): [number, number] => [plain(p[0]), plain(p[1])]);
      const still = () => !disposed && documentEpoch() === epoch;
      if (still() && points.length > 0 && points.every((p) => p.every(Number.isFinite))) {
        void fitPoints(points, still).catch(fail);
      }
    });
  }
  /** Punktene tegnes mens eleven skriver, når feltene er rene tall; ellers når feltet forlates. */
  function soon(current = rows()) {
    clearTimeout(timer);
    const typed = current.filter(complete);
    if (!typed.every((p) => p.every((v) => Number.isFinite(plain(v))))) return;
    timer = setTimeout(() => void commit().catch(reported), 300);
  }
  onCleanup(() => timer !== undefined && void commit().catch(reported));

  function setField(row: number, column: 0 | 1, value: string) {
    if (locked()) return;
    const next = rows().map((p): Point => [p[0], p[1]]);
    next[row][column] = value;
    const shown = padded(next);
    setRows(shown);
    soon(shown);
  }

  function remove(row: number) {
    if (locked()) return;
    const next = padded(rows().filter((_, i) => i !== row));
    setRows(next);
    setSelectedPoint(undefined);
    void commit(next).catch(reported);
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
    if (event.key === "Enter") void commit().catch(reported);
    const to = event.key === "Enter" ? (tabbedFrom ?? column) : column;
    tabbedFrom = undefined;
    // Rad lagt til nederst finnes først etter neste tegning.
    queueMicrotask(() => focusField(row + step, to));
  }

  function paste(event: ClipboardEvent, row: number, column: 0 | 1) {
    const found = pasted(event.clipboardData?.getData("text/plain") ?? "");
    if (!found) return;
    event.preventDefault();
    if (locked()) return;
    // En linje som kan leses på flere måter, gjettes ikke: ingenting limes inn.
    if (found.unreadable.length > 0) {
      const lines = found.unreadable.join(", ");
      return setProblem(() => t("regression.unreadable", { lines }));
    }
    // Komma i tall fra et norsk regneark gjøres om til punktum, og eleven får vite det. Skrevet for
    // hånd gir `2,5` motorens forklaring (brukerens valg 2026-12-10, docs/regresjon.md).
    let converted = 0;
    const point = (cell: string | undefined) => {
      const m = cell === undefined ? null : DECIMAL_COMMA.exec(cell);
      if (!m) return cell;
      converted += 1;
      return `${m[1]}.${m[2]}`;
    };
    const clipped = found.rows.map(([x, y]): Clipped => [point(x) ?? x, point(y)]);
    const next = rows().map((p): Point => [p[0], p[1]]);
    clipped.forEach(([x, y], i) => {
      const at = row + i;
      while (next.length <= at) next.push(["", ""]);
      // Limes det inn i y-kolonnen, er bare første verdi i hver linje med. Med én kolonne i
      // utklippet står y; med to gjelder utklippet, også en tom y.
      if (column === 1) next[at][1] = x;
      else next[at] = [x, y ?? next[at][1]];
    });
    const shown = padded(next);
    setRows(shown);
    if (converted > 0) inform(() => t("regression.commaConverted", { count: converted }), "info");
    void commit(shown).catch(reported);
  }

  /** Raden i tabellen sin plass i datalisten, når raden er ferdig utfylt. */
  function pointIndex(row: number) {
    const all = rows();
    if (!complete(all[row])) return undefined;
    return all.slice(0, row).filter(complete).length;
  }

  /**
   * Vis datasettet `id`, eller en tom tabell. Det som står i tabellen, sendes først til datasettet
   * det hører til, og tabellen er stengt til det nye datasettet er lest inn. Avvises det som står,
   * byttes det ikke. Gir `true` når byttet er gjort.
   */
  function choose(id: number | null): Promise<boolean> {
    setPointed(undefined);
    return holding(async () => {
      try {
        await commit();
      } catch (reason) {
        reported(reason);
        return false;
      }
      return saves(async () => {
        if (disposed) return false;
        table++;
        synced = [];
        setRows([["", ""]]);
        setProblem();
        setChosen(undefined);
        setSelectedPoint(undefined);
        setDataset(id);
        if (id === null) return true;
        const found = await regressionApi.datasets();
        // oxlint-disable-next-line typescript/no-unnecessary-condition -- panelet kan være lukket under `await`
        if (disposed) return true;
        setLists(found);
        show(found.find((l) => l.id === id));
        return true;
      });
    });
  }

  function apply() {
    const kind = chosen();
    const options = modelOptions();
    if (!kind || !current(kind)?.fitted || locked()) return;
    void holding(async () => {
      try {
        await commit();
      } catch (reason) {
        return reported(reason);
      }
      await saves(async () => {
        const id = dataset();
        if (id === null || disposed) return;
        const result = await change(regressionApi.apply(id, kind, options));
        // oxlint-disable-next-line typescript/no-unnecessary-condition -- panelet kan være lukket under `await`
        if (!result || disposed) return;
        if (result.status === "error") return setProblem(() => errorText(result));
        setProblem();
        inform(() => t("regression.applied", { row: result.row.input }), "info");
      });
    }).catch(fail);
  }

  const options = () => modelOptions();
  // Andre valg gjør svaret ugyldig i samme øyeblikk; `flush()` slår av «Bruk modellen» før
  // hendelsen er ferdig (Solid 2 oppdaterer ellers siden først ved neste flush).
  const setOption = (patch: Partial<ReturnType<typeof modelOptions>>) => {
    setModelOptions({ ...options(), ...patch });
    flush();
  };

  return (
    <div class="panel-body table-panel regression-panel">
      <div class="regression-head">
        <Show when={lists().length > 0}>
          <label class="table-list">
            {t("regression.data")}
            <select
              value={dataset() ?? ""}
              disabled={locked()}
              onChange={(e) => {
                const select = e.currentTarget;
                void choose(select.value ? Number(select.value) : null)
                  .then((done) => {
                    if (!done) select.value = String(dataset() ?? "");
                  })
                  .catch(fail);
              }}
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
          <button
            type="button"
            class="tekstknapp kant"
            disabled={locked()}
            onClick={() => void choose(null).catch(fail)}
          >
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
            <For keyed={false} each={rows()}>
              {(point, row) => (
                <tr
                  class={{
                    selected: selectedPoint() !== undefined && selectedPoint() === pointIndex(row),
                  }}
                >
                  <For keyed={false} each={point()}>
                    {(value, column) => (
                      <td>
                        <input
                          type="text"
                          inputmode="decimal"
                          aria-label={t(column === 0 ? "table.x" : "table.y", { row: row + 1 })}
                          value={value()}
                          readonly={locked()}
                          onFocus={() => setSelectedPoint(pointIndex(row))}
                          onInput={(e) => setField(row, column as 0 | 1, e.currentTarget.value)}
                          onChange={() => void commit().catch(reported)}
                          onKeyDown={(e) => keys(e, row, column as 0 | 1)}
                          onPaste={(e) => paste(e, row, column as 0 | 1)}
                        />
                      </td>
                    )}
                  </For>
                  <td>
                    <Show when={!blank(point())}>
                      <button
                        type="button"
                        class="icon-button"
                        tabindex="-1"
                        disabled={locked()}
                        aria-label={t("table.removeRow", { row: row + 1 })}
                        onClick={() => remove(row)}
                      >
                        ×
                      </button>
                    </Show>
                  </td>
                </tr>
              )}
            </For>
          </tbody>
        </table>
      </div>
      <Show when={dataset() !== null}>
        <fieldset class="regression-models">
          <legend>{t("regression.models")}</legend>
          <For each={REGRESSION_MODELS}>
            {(kind) => {
              const fit = () => latest(kind);
              const now = () => current(kind);
              const mark = NO_CONSTANT[kind];
              return (
                <div
                  class={[
                    "regression-model",
                    { unavailable: !!fit()?.error, chosen: chosen() === kind },
                  ]}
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
                    {/* Bare for svaret på dataene og valgene slik de er nå; mens et nytt ventes, står plassen tom. */}
                    <Show when={fit()?.fitted && fit()}>
                      {(fitted) => (
                        <span class={["model-r2", { stale: !now() }]}>
                          {r2Label(fitted().rSquared)}
                        </span>
                      )}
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
                        aria-pressed={ariaBool(!options().natural)}
                        onClick={() => setOption({ natural: false })}
                      >
                        {EXPONENTIAL.base}
                      </button>
                      <button
                        type="button"
                        class="tekstknapp kant mat"
                        aria-pressed={ariaBool(options().natural)}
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
                      readonly={locked()}
                      onChange={(e) => setOption({ custom: e.currentTarget.value })}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") setOption({ custom: e.currentTarget.value });
                      }}
                    />
                  </Show>
                  <Show when={fit()?.error}>
                    {(error) => <p class="hint model-why">{errorText(error())}</p>}
                  </Show>
                </div>
              );
            }}
          </For>
        </fieldset>
        <div class="regression-actions">
          <button
            type="button"
            class="primary"
            disabled={!chosenFits() || locked()}
            onClick={apply}
          >
            {t("regression.apply")}
          </button>
        </div>
      </Show>
    </div>
  );
}
