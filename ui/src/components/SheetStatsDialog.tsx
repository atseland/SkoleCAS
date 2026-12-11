// Statistikk og regresjon for tallene i et område. Alle tall regnes ut i Rust; her tegnes
// histogrammet, boksplottet og spredningsplottet som SVG i designsystemets farger.
import { createDeferred, createSignal, For, isPending, Show } from "solid-js";
import { showCopied } from "../dataView";
import { errorText, t, type Key } from "../i18n";
import {
  columnName,
  MODELS,
  rangeName,
  sheetApi,
  type Model,
  type OneVariable,
  type Regression,
  type StatsRequest,
} from "../sheet";
import { change, fail, revision } from "../state";
import Dialog from "./Dialog";
import Formula from "./Formula";
import { ariaBool } from "../aria";

const WIDTH = 352;

/** Verdi → posisjon, med litt luft når alle verdiene er like. */
function scale(low: number, high: number, from: number, to: number) {
  const [a, b] = low === high ? [low - 1, high + 1] : [low, high];
  return (v: number) => from + ((v - a) / (b - a)) * (to - from);
}

const value = (stats: OneVariable, key: string) =>
  stats.rows.find((r) => r.key === key)?.value ?? "";

/** Rekkefølgen i designet; Rust leverer radene i beregningsrekkefølge. */
const ORDER = [
  "n",
  "sum",
  "mean",
  "median",
  "min",
  "max",
  "q1",
  "q3",
  "stdSample",
  "stdPopulation",
];
const ordered = (stats: OneVariable) =>
  [...stats.rows].sort((a, b) => ORDER.indexOf(a.key) - ORDER.indexOf(b.key));

function Histogram(props: { stats: OneVariable }) {
  const geometry = () => {
    const { bins, five, labels } = props.stats;
    const low = bins[0]?.start ?? five[0];
    const high = bins[bins.length - 1]?.end ?? five[4];
    const x = scale(low, high, 34, 342);
    const tallest = Math.max(1, ...bins.map((b) => b.count));
    const bars = bins.map((b) => {
      const height = (b.count / tallest) * 100;
      const left = x(b.start) + 2;
      return { left, width: x(b.end) - x(b.start) - 4, height, count: b.count };
    });
    return { bars, low: x(low), high: x(high), labels };
  };
  const label = () =>
    t("sheet.stats.histogramLabel", {
      counts: props.stats.bins.map((b) => b.count).join(", "),
      low: props.stats.labels.low,
      high: props.stats.labels.high,
    });
  return (
    <svg width={WIDTH} height="170" viewBox="0 0 352 170" role="img" aria-label={label()}>
      <path class="g-rute" d="M30 30H340M30 70H340M30 110H340" />
      <For each={geometry().bars}>
        {(bar) => (
          <>
            <rect
              class="stats-bar"
              x={bar.left}
              y={142 - bar.height}
              width={bar.width}
              height={bar.height}
            />
            <Show when={bar.count > 0}>
              <text
                class="g-tall"
                x={bar.left + bar.width / 2}
                y={142 - bar.height - 8}
                text-anchor="middle"
              >
                {bar.count}
              </text>
            </Show>
          </>
        )}
      </For>
      <path class="g-akse" d="M30 142H344" />
      <text class="g-tall" x={geometry().low} y="162" text-anchor="middle">
        {geometry().labels.low}
      </text>
      <text class="g-tall" x={geometry().high} y="162" text-anchor="middle">
        {geometry().labels.high}
      </text>
    </svg>
  );
}

function Boxplot(props: { stats: OneVariable }) {
  const x = () => scale(props.stats.five[0], props.stats.five[4], 34, 318);
  const label = () =>
    t("sheet.stats.boxplotLabel", {
      min: value(props.stats, "min"),
      q1: value(props.stats, "q1"),
      median: value(props.stats, "median"),
      q3: value(props.stats, "q3"),
      max: value(props.stats, "max"),
    });
  const ends = () => {
    const [min, q1, median, q3, max] = props.stats.five.map(x());
    return { min, q1, median, q3, max };
  };
  return (
    <svg width={WIDTH} height="80" viewBox="0 0 352 80" role="img" aria-label={label()}>
      <path
        class="stats-line"
        d={`M${ends().min} 28V52M${ends().min} 40H${ends().q1}M${ends().q3} 40H${ends().max}M${ends().max} 28V52`}
      />
      <rect class="stats-bar" x={ends().q1} y="22" width={ends().q3 - ends().q1} height="36" />
      <path d={`M${ends().median} 22v36`} style={{ stroke: "var(--blekk)", "stroke-width": "3" }} />
      <text class="g-tall" x={ends().min} y="74" text-anchor="middle">
        {value(props.stats, "min")}
      </text>
      <text class="g-tall" x={ends().q1} y="74" text-anchor="middle">
        {value(props.stats, "q1")}
      </text>
      <text class="g-tall" x={ends().median} y="14" text-anchor="middle">
        {value(props.stats, "median")}
      </text>
      <text class="g-tall" x={ends().q3} y="74" text-anchor="middle">
        {value(props.stats, "q3")}
      </text>
      <text class="g-tall" x={ends().max} y="74" text-anchor="middle">
        {value(props.stats, "max")}
      </text>
    </svg>
  );
}

function Scatter(props: { fit: Regression }) {
  const H = 240;
  const geometry = () => {
    const { points, curve } = props.fit;
    const xs = points.map((p) => p[0]);
    const ys = points.map((p) => p[1]);
    const x0 = Math.min(...xs);
    const x1 = Math.max(...xs);
    const y0 = Math.min(...ys);
    const y1 = Math.max(...ys);
    const x = scale(x0, x1, 56, WIDTH - 12);
    const y = scale(y0, y1, H - 36, 16);
    const line = curve.map(([a, b], i) => `${i ? "L" : "M"}${x(a)} ${y(b)}`).join("");
    return { x, y, line, x0: x(x0), x1: x(x1), y0: y(y0), y1: y(y1) };
  };
  return (
    <svg
      width={WIDTH}
      height={H}
      viewBox={`0 0 ${WIDTH} ${H}`}
      role="img"
      aria-label={t("sheet.stats.scatter")}
    >
      <path class="g-akse" d={`M52 8V${H - 28}H${WIDTH - 4}`} />
      <path class="stats-line" d={geometry().line} />
      <For each={props.fit.points}>
        {([a, b]) => (
          <circle
            cx={geometry().x(a)}
            cy={geometry().y(b)}
            r="4"
            style={{ fill: "var(--matte)" }}
          />
        )}
      </For>
      <text class="g-tall" x={geometry().x0} y={H - 8} text-anchor="middle">
        {props.fit.ends.x0}
      </text>
      <text class="g-tall" x={geometry().x1} y={H - 8} text-anchor="middle">
        {props.fit.ends.x1}
      </text>
      <text class="g-tall" x="46" y={geometry().y1 + 5} text-anchor="end">
        {props.fit.ends.y1}
      </text>
      <text class="g-tall" x="46" y={geometry().y0 + 5} text-anchor="end">
        {props.fit.ends.y0}
      </text>
    </svg>
  );
}

export default function SheetStatsDialog(props: { request: StatsRequest; onClose: () => void }) {
  // oxlint-disable-next-line solid/reactivity -- fast: `Show keyed` i SheetPanel lager ny dialog for en ny forespørsel
  const { mode: firstMode, range, area: whole, part: firstPart } = props.request;
  const [mode, setMode] = createSignal(firstMode);
  const [model, setModel] = createSignal<Model>("linear");
  const [problem, setProblem] = createSignal<string>();
  /** Kolonnene hver for seg, når merkingen har flere (men ikke uoverkommelig mange). */
  const columns =
    whole.right > whole.left && whole.right - whole.left < 26
      ? Array.from({ length: whole.right - whole.left + 1 }, (_, i) => {
          const col = whole.left + i;
          return {
            name: columnName(col),
            range: rangeName({ active: { col, row: whole.top }, end: { col, row: whole.bottom } }),
          };
        })
      : [];
  /** Regresjon trenger x i én kolonne og y i den neste. */
  const paired = whole.right - whole.left === 1;
  /** Et eksempel på en merking regresjon kan bruke. */
  const example = rangeName({
    active: { col: whole.left, row: whole.top },
    end: { col: whole.left + 1, row: Math.max(whole.bottom, whole.top + 7) },
  });
  // Fra en regresjon er det y-verdiene man vanligvis vil se på for seg.
  const [part, setPart] = createSignal(
    firstPart ?? (firstMode === "two" ? (columns[columns.length - 1]?.range ?? range) : range),
  );

  // I den andre modusen hentes ingenting, og forrige svar står (som `latest` i 1.x).
  const one = createDeferred(
    (previous?: Awaited<ReturnType<typeof sheetApi.statsOne>>) => {
      if (mode() !== "one") return previous;
      revision();
      return sheetApi.statsOne(part());
    },
    { loadingValue: undefined },
  );
  const two = createDeferred(
    (previous?: Awaited<ReturnType<typeof sheetApi.regression>>) => {
      if (mode() !== "two") return previous;
      revision();
      return sheetApi.regression(range, model());
    },
    { loadingValue: undefined },
  );
  const result = <T,>(reply: { status: "ok"; result: T } | { status: "error" } | undefined) =>
    reply?.status === "ok" ? reply.result : undefined;
  const failure = () => {
    const reply = mode() === "one" ? one() : two();
    return reply?.status === "error" ? errorText(reply.error) : problem();
  };

  /** «8 tall fra kolonne A» når tallene kommer fra én kolonne. */
  const subtitle = () => {
    const stats = mode() === "one" ? result(one()) : undefined;
    if (!stats) return undefined;
    const count = value(stats, "n");
    const single =
      whole.right === whole.left
        ? columnName(whole.left)
        : columns.find((c) => c.range === part())?.name;
    return single
      ? t("sheet.stats.subColumn", { count, column: single })
      : t("sheet.stats.sub", { count });
  };

  async function toGraphics() {
    const points = result(two())?.points;
    if (!points) return;
    const reply = await change(sheetApi.toGraphics(range, model()));
    if (reply?.status === "ok") {
      props.onClose();
      void showCopied(reply.result, points);
    } else if (reply) setProblem(errorText(reply.error));
  }

  /** Tallene som tekst, én verdi per linje: navn, tabulator, verdi. */
  function numbers(): string {
    const stats = mode() === "one" ? result(one()) : undefined;
    if (stats)
      return ordered(stats)
        .map((r) => `${t(`sheet.stat.${r.key}` as Key)}\t${r.value}`)
        .join("\n");
    const fit = result(two());
    return fit ? `${t("sheet.stats.formula")}\t${fit.formula.text}\nR²\t${fit.r2}` : "";
  }
  /** Motoren har ikke svart for gjeldende kolonne og modus ennå; da er tallene som vises, fra før. */
  const waiting = () => {
    const reply = mode() === "one" ? one : two;
    return reply() === undefined || isPending(reply);
  };
  const copyNumbers = () => {
    const text = waiting() ? "" : numbers();
    if (text) void navigator.clipboard.writeText(text).catch(fail);
  };

  return (
    <Dialog
      title={t("sheet.stats.title", { range })}
      subtitle={subtitle()}
      onCancel={props.onClose}
    >
      <div class="stats">
        <button
          type="button"
          class="ikonknapp stats-close"
          aria-label={t("common.close")}
          title={t("common.close")}
          onClick={() => props.onClose()}
        >
          <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M6 6l12 12M18 6 6 18" />
          </svg>
        </button>
        <div class="stats-top">
          <div class="segment" role="group" aria-label={t("sheet.stats.kind")}>
            <button
              type="button"
              aria-pressed={ariaBool(mode() === "one")}
              onClick={() => setMode("one")}
            >
              {t("sheet.stats.one")}
            </button>
            <button
              type="button"
              aria-pressed={ariaBool(mode() === "two")}
              disabled={!paired}
              aria-describedby={paired ? undefined : "stats-needs-two"}
              onClick={() => setMode("two")}
            >
              {t("sheet.stats.two")}
            </button>
          </div>
          <Show when={!paired}>
            <p class="hjelp" id="stats-needs-two">
              {t("sheet.stats.needsTwo", { example })}
            </p>
          </Show>
        </div>
        <Show when={mode() === "one" && columns.length > 0}>
          <label class="stats-pick">
            {t("sheet.stats.data")}
            <select
              class="felt liten-felt tekst"
              value={part()}
              onChange={(e) => setPart(e.currentTarget.value)}
            >
              <option value={range} selected={part() === range}>
                {t("sheet.stats.all")}
              </option>
              <For each={columns}>
                {(c) => (
                  <option value={c.range} selected={part() === c.range}>
                    {t("sheet.stats.column", { column: c.name })}
                  </option>
                )}
              </For>
            </select>
          </label>
        </Show>
        <Show when={mode() === "one" && columns.length > 0 && part() === range}>
          <p class="hjelp">{t("flow.mixedColumns")}</p>
        </Show>
        <Show when={mode() === "two"}>
          <label class="stats-pick">
            {t("sheet.stats.model")}
            <select
              class="felt liten-felt tekst"
              autofocus
              value={model()}
              onChange={(e) => {
                setProblem(undefined);
                setModel(e.currentTarget.value as Model);
              }}
            >
              <For each={MODELS}>
                {(m) => <option value={m}>{t(`sheet.model.${m}` as Key)}</option>}
              </For>
            </select>
          </label>
        </Show>
        <Show when={failure()}>
          <p class="error" role="alert">
            {failure()}
          </p>
        </Show>
        <Show when={mode() === "one" && result(one())}>
          {(stats) => (
            <div class="stats-body">
              <dl class="stats-values">
                <For each={ordered(stats())}>
                  {(row) => (
                    <div data-stat={row.key}>
                      <dt>{t(`sheet.stat.${row.key}` as Key)}</dt>
                      <dd>{row.value}</dd>
                    </div>
                  )}
                </For>
              </dl>
              <div class="stats-plots">
                <h3 class="gruppetittel">{t("sheet.stats.histogram")}</h3>
                <Histogram stats={stats()} />
                <h3 class="gruppetittel">{t("sheet.stats.boxplot")}</h3>
                <Boxplot stats={stats()} />
              </div>
            </div>
          )}
        </Show>
        <Show when={mode() === "two" && result(two())}>
          {(fit) => (
            <div class="stats-body">
              <div class="stats-plots">
                <p class="stats-formula" data-formula={fit().formula.text}>
                  <Formula latex={fit().formula.latex} text={fit().formula.text} />
                </p>
                <p class="stats-r2">R² = {fit().r2}</p>
              </div>
              <Scatter fit={fit()} />
            </div>
          )}
        </Show>
        <div class="dialogfot">
          <button
            type="button"
            class="tekstknapp kant venstre"
            disabled={waiting() || numbers() === ""}
            onClick={copyNumbers}
          >
            <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
              <rect x="8" y="8" width="12" height="12" rx="2" />
              <path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2" />
            </svg>
            {t("sheet.stats.copy")}
          </button>
          <Show when={mode() === "two"}>
            <button
              type="button"
              class="tekstknapp primar"
              disabled={!result(two())}
              onClick={() => void toGraphics()}
            >
              {t("sheet.stats.toGraphics")}
            </button>
          </Show>
          <button
            type="button"
            class={mode() === "two" ? "tekstknapp kant" : "tekstknapp primar"}
            onClick={() => props.onClose()}
          >
            {t("common.close")}
          </button>
        </div>
      </div>
    </Dialog>
  );
}
