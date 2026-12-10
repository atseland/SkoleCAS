// Verditabellen: funksjonsverdier side om side, og en tabell der punkter skrives inn for hånd.
// Verdiene regnes ut i Rust og følger gliderne.
import { createEffect, createSignal, For, Index, Show } from "solid-js";
import { errorText, t, type Key } from "../i18n";
import { setDrill } from "../layout";
import { change, documentState, fail, revision } from "../state";
import { mainInput } from "./A11yAnnouncer";
import "../styles/table.css";
import {
  leftOut,
  manualId,
  setLeftOut,
  setManualId,
  setTableInterval,
  setTableMode,
  tableApi,
  tableInterval,
  tableMode,
  type FunctionColumn,
  type ManualTable,
  type Point,
  type Table,
} from "../tableApi";
import { newest, serial } from "../queue";
import { createWording } from "../wording";

const FIELDS: { key: "start" | "end" | "step"; label: Key }[] = [
  { key: "start", label: "table.start" },
  { key: "end", label: "table.end" },
  { key: "step", label: "table.step" },
];

/** Funksjonsverdiene. Med `only` vises bare den funksjonen, uten valg av funksjoner (CAS-raden). */
function Values(props: { only?: number }) {
  // `undefined` til de er hentet, så den tomme tilstanden ikke blinker.
  // Lik liste regnes som uendret, så verdiene ikke hentes to ganger per endring.
  const [loaded, setFunctions] = createSignal<FunctionColumn[] | undefined>(undefined, {
    equals: (a, b) => JSON.stringify(a) === JSON.stringify(b),
  });
  const functions = () =>
    (loaded() ?? []).filter((f) => props.only === undefined || f.id === props.only);
  const [table, setTable] = createSignal<Table>();
  const [problem, setProblem] = createWording();

  createEffect(() => {
    revision();
    tableApi.functions().then(setFunctions).catch(fail);
  });

  const ask = newest();
  createEffect(() => {
    revision();
    const ids = functions()
      .map((f) => f.id)
      .filter((id) => props.only !== undefined || !leftOut().has(id));
    const { start, end, step } = tableInterval();
    const current = ask();
    tableApi
      .values(ids, start, end, step)
      .then((reply) => {
        if (!current()) return;
        if (reply.status === "ok") {
          setTable(reply.table);
          setProblem();
        } else {
          setTable(undefined);
          setProblem(() => errorText(reply.error));
        }
      })
      .catch(fail);
  });

  const toggle = (id: number, on: boolean) => {
    const next = new Set(leftOut());
    if (on) next.delete(id);
    else next.add(id);
    setLeftOut(next);
  };

  /** Vis inntastingen (CAS, eller Utforsk i 3D), som tabellen har byttet ut, og sett markøren i den. */
  function toInput() {
    setDrill(undefined);
    queueMicrotask(() => mainInput()?.focus());
  }

  return (
    <Show
      when={functions().length > 0}
      fallback={
        <Show when={loaded()}>
          <div class="empty-state">
            <p class="hint">{t("table.noFunctions")}</p>
            <button type="button" class="primary" onClick={toInput}>
              {t("layout.table.goInput")}
            </button>
          </div>
        </Show>
      }
    >
      <Show when={props.only === undefined}>
        <fieldset class="table-functions">
          <legend class="visually-hidden">{t("table.functions")}</legend>
          <For each={functions()}>
            {(f) => (
              <label class="funksjonsvalg">
                <input
                  type="checkbox"
                  checked={!leftOut().has(f.id)}
                  onChange={(e) => toggle(f.id, e.currentTarget.checked)}
                />
                <svg class="strek" viewBox="0 0 28 20" aria-hidden="true">
                  <path d="M2 10h24" style={{ stroke: `var(${f.color})` }} />
                </svg>
                <span class="mat">{`${f.name}(${f.variable})`}</span>
              </label>
            )}
          </For>
        </fieldset>
      </Show>
        <div class="table-interval">
          <For each={FIELDS}>
            {(field) => (
              <label>
                {t(field.label)}
                <input
                  type="text"
                  inputmode="decimal"
                  class="field"
                  value={tableInterval()[field.key]}
                  onInput={(e) =>
                    setTableInterval({ ...tableInterval(), [field.key]: e.currentTarget.value })
                  }
                />
              </label>
            )}
          </For>
        </div>
        <Show when={problem()}>
          <p class="error" role="alert">
            {problem()}
          </p>
        </Show>
        <Show when={table()}>
          {(data) => (
            <div class="table-scroll" tabindex="0">
              <table class="value-table" aria-label={t("panel.table")}>
                <thead>
                  <tr>
                    <th scope="col">x</th>
                    <Index each={data().columns}>
                      {(f) => (
                        <th scope="col" class="mat" style={{ color: `var(${f().color})` }}>
                          {`${f().name}(${f().variable})`}
                        </th>
                      )}
                    </Index>
                  </tr>
                </thead>
                <tbody>
                  <Index each={data().rows}>
                    {(row) => (
                      <tr>
                        <th scope="row">{row().x}</th>
                        <Index each={row().values}>{(value) => <td>{value()}</td>}</Index>
                      </tr>
                    )}
                  </Index>
                </tbody>
              </table>
              <Show when={data().truncated}>
                <p class="hint">{t("table.truncated", { count: data().rows.length })}</p>
              </Show>
            </div>
          )}
        </Show>
    </Show>
  );
}

const complete = (p: Point) => p[0].trim() !== "" && p[1].trim() !== "";
const blank = (p: Point) => p[0].trim() === "" && p[1].trim() === "";
/** Alltid en tom rad nederst å skrive i. */
const padded = (rows: Point[]): Point[] =>
  rows.length && blank(rows[rows.length - 1]) ? rows : [...rows, ["", ""]];

function Points() {
  let body!: HTMLTableSectionElement;
  const [lists, setLists] = createSignal<ManualTable[]>([]);
  const [rows, setRows] = createSignal<Point[]>([["", ""]]);
  const [problem, setProblem] = createWording();
  /** Radene slik de sist stod i dokumentet, så egne halvferdige rader ikke overskrives. */
  let synced = "";
  const saves = serial();

  function show(list: ManualTable | undefined) {
    const next = JSON.stringify(list?.rows ?? []);
    if (next === synced) return;
    synced = next;
    const unfinished = list ? rows().filter((p) => !complete(p) && !blank(p)) : [];
    setRows(padded([...(list?.rows ?? []), ...unfinished]));
  }

  createEffect(() => {
    revision();
    const id = manualId();
    void saves
      .settled()
      .then(() => tableApi.manual())
      .then((found) => {
        setLists(found);
        if (id !== manualId()) return;
        const list = found.find((l) => l.id === id);
        // Listen er slettet eller angret bort.
        if (id !== null && !list) {
          setManualId(null);
          synced = "";
          return setRows([["", ""]]);
        }
        if (list) show(list);
      })
      .catch(fail);
  });

  function choose(id: number | null) {
    synced = "";
    setRows([["", ""]]);
    setProblem();
    setManualId(id);
  }

  function commit() {
    void saves(async () => {
      const ready = rows().filter(complete);
      if (manualId() === null && ready.length === 0) return;
      const reply = await tableApi.setManual(manualId(), ready);
      const { error } = reply;
      setProblem(error ? () => errorText(error) : undefined);
      if (error) return;
      synced = JSON.stringify(ready);
      setManualId(reply.id);
      await change(Promise.resolve());
    }).catch(fail);
  }

  function setField(row: number, column: 0 | 1, value: string) {
    const next = rows().map((p): Point => [p[0], p[1]]);
    next[row][column] = value;
    setRows(padded(next));
  }

  function remove(row: number) {
    setRows(padded(rows().filter((_, i) => i !== row)));
    commit();
  }

  function keys(event: KeyboardEvent, row: number, column: 0 | 1) {
    const step = { Enter: 1, ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    if (event.key === "Enter") commit();
    const target = body.rows[row + step]?.querySelectorAll("input")[column];
    target?.focus();
  }

  return (
    <>
      <label class="table-list">
        {t("table.list")}
        <select
          value={manualId() ?? ""}
          onChange={(e) => choose(e.currentTarget.value ? Number(e.currentTarget.value) : null)}
        >
          <option value="" selected={manualId() === null}>
            {t("table.newList")}
          </option>
          <For each={lists()}>
            {(l) => (
              <option value={l.id} selected={manualId() === l.id}>
                {l.name}
              </option>
            )}
          </For>
        </select>
      </label>
      <Show when={problem()}>
        <p class="error" role="alert">
          {problem()}
        </p>
      </Show>
      <div class="table-scroll">
        <table class="value-table points" aria-label={t("table.points")}>
          <thead>
            <tr>
              <th scope="col">x</th>
              <th scope="col">y</th>
              <th />
            </tr>
          </thead>
          <tbody ref={body}>
            <Index each={rows()}>
              {(point, row) => (
                <tr>
                  <Index each={point()}>
                    {(value, column) => (
                      <td>
                        <input
                          type="text"
                          inputmode="decimal"
                          aria-label={t(column === 0 ? "table.x" : "table.y", { row: row + 1 })}
                          value={value()}
                          onInput={(e) => setField(row, column as 0 | 1, e.currentTarget.value)}
                          onChange={commit}
                          onKeyDown={(e) => keys(e, row, column as 0 | 1)}
                        />
                      </td>
                    )}
                  </Index>
                  <td>
                    <Show when={!blank(point())}>
                      <button
                        type="button"
                        class="icon-button"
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
    </>
  );
}

/** Verditabellen for én funksjon, under CAS-raden som eier den. Intervallet deles med panelet. */
export function FunctionTable(props: { id: number }) {
  return (
    <div class="table-panel cas-table">
      <Values only={props.id} />
    </div>
  );
}

export default function TablePanel() {
  // Punktlistene (x, y) hører til 2D; i rommet er det bare verditabellen.
  const plane = () => documentState().surface === "plane";
  const mode = () => (plane() ? tableMode() : "functions");
  return (
    <div class="panel-body table-panel">
      <Show when={plane()}>
        <div class="table-modes" role="group" aria-label={t("table.kind")}>
          <button
            type="button"
            aria-pressed={tableMode() === "functions"}
            onClick={() => setTableMode("functions")}
          >
            {t("table.values")}
          </button>
          <button
            type="button"
            aria-pressed={tableMode() === "points"}
            onClick={() => setTableMode("points")}
          >
            {t("table.points")}
          </button>
        </div>
      </Show>
      <Show when={mode() === "functions"} fallback={<Points />}>
        <Values />
      </Show>
    </div>
  );
}
