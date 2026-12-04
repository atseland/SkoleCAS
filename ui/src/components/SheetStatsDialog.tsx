// Statistikk og regresjon for tallene i et område. Alle tall regnes ut i Rust; her tegnes
// histogrammet, boksplottet og spredningsplottet.
import { createEffect, createResource, createSignal, For, Show } from "solid-js";
import { showCopied } from "../dataView";
import { errorText, t, type Key } from "../i18n";
import {
  bounds,
  columnName,
  MODELS,
  parseSelection,
  rangeName,
  sheetApi,
  type Model,
  type OneVariable,
  type Regression,
  type StatsRequest,
} from "../sheet";
import { cssColors, fitCanvas } from "../canvas";
import { change, revision } from "../state";
import { colors } from "../theme";
import Dialog from "./Dialog";
import Formula from "./Formula";

const WIDTH = 460;
const MARGIN = 28;

/** Temaets farger. */
const themeColors = () => cssColors(document.documentElement);

/** Lerret i riktig oppløsning, tømt og klart til tegning. */
function prepare(canvas: HTMLCanvasElement, height: number) {
  const ctx = fitCanvas(canvas, WIDTH, height).ctx!;
  ctx.font = "11px system-ui, sans-serif";
  ctx.textAlign = "center";
  return ctx;
}

/** Verdi → piksel, med litt luft når alle verdiene er like. */
function scale(low: number, high: number, from: number, to: number) {
  const [a, b] = low === high ? [low - 1, high + 1] : [low, high];
  return (v: number) => from + ((v - a) / (b - a)) * (to - from);
}

function Distribution(props: { stats: OneVariable }) {
  let canvas!: HTMLCanvasElement;
  const HEIGHT = 230;
  createEffect(() => {
    colors();
    const { bins, five, labels } = props.stats;
    const ctx = prepare(canvas, HEIGHT);
    const css = themeColors();
    const [min, q1, median, q3, max] = five;
    const low = bins[0]?.start ?? min;
    const high = bins[bins.length - 1]?.end ?? max;
    const x = scale(low, high, MARGIN, WIDTH - MARGIN);
    const tallest = Math.max(1, ...bins.map((b) => b.count));
    const base = 140;
    ctx.strokeStyle = css("--axis");
    ctx.fillStyle = css("--accent-soft");
    for (const bin of bins) {
      const height = (bin.count / tallest) * (base - 20);
      const left = x(bin.start);
      const width = x(bin.end) - left;
      ctx.fillRect(left, base - height, width, height);
      ctx.strokeRect(left, base - height, width, height);
    }
    ctx.fillStyle = css("--axis-label");
    for (const bin of bins) {
      if (bin.count) {
        const height = (bin.count / tallest) * (base - 20);
        ctx.fillText(String(bin.count), (x(bin.start) + x(bin.end)) / 2, base - height - 4);
      }
    }
    ctx.fillText(labels.low, x(low), base + 14);
    ctx.fillText(labels.high, x(high), base + 14);

    // Boksplottet under, på samme akse.
    const mid = 190;
    ctx.beginPath();
    for (const [from, to] of [[min, q1], [q3, max]]) {
      ctx.moveTo(x(from), mid);
      ctx.lineTo(x(to), mid);
    }
    for (const end of [min, max]) {
      ctx.moveTo(x(end), mid - 8);
      ctx.lineTo(x(end), mid + 8);
    }
    ctx.stroke();
    ctx.fillStyle = css("--accent-soft");
    ctx.fillRect(x(q1), mid - 14, x(q3) - x(q1), 28);
    ctx.strokeRect(x(q1), mid - 14, x(q3) - x(q1), 28);
    ctx.beginPath();
    ctx.moveTo(x(median), mid - 14);
    ctx.lineTo(x(median), mid + 14);
    ctx.stroke();
    ctx.fillStyle = css("--axis-label");
    ctx.fillText(labels.median, x(median), mid + 28);
  });
  return (
    <canvas
      ref={canvas}
      class="stats-plot"
      style={{ height: `${HEIGHT}px` }}
      role="img"
      aria-label={t("sheet.stats.plot")}
    />
  );
}

function Scatter(props: { fit: Regression }) {
  let canvas!: HTMLCanvasElement;
  const HEIGHT = 240;
  createEffect(() => {
    colors();
    const { points, curve, ends } = props.fit;
    const ctx = prepare(canvas, HEIGHT);
    const css = themeColors();
    const xs = points.map((p) => p[0]);
    const ys = points.map((p) => p[1]);
    const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    const x = scale(x0, x1, MARGIN + 12, WIDTH - MARGIN);
    const y = scale(y0, y1, HEIGHT - MARGIN, MARGIN / 2);
    ctx.strokeStyle = css("--grid");
    ctx.strokeRect(MARGIN, 4, WIDTH - MARGIN - 12, HEIGHT - MARGIN + 4);
    ctx.strokeStyle = css("--obj-2");
    ctx.lineWidth = 2;
    ctx.beginPath();
    curve.forEach(([a, b], i) => (i ? ctx.lineTo(x(a), y(b)) : ctx.moveTo(x(a), y(b))));
    ctx.stroke();
    ctx.fillStyle = css("--accent");
    for (const [a, b] of points) {
      ctx.beginPath();
      ctx.arc(x(a), y(b), 3.5, 0, 2 * Math.PI);
      ctx.fill();
    }
    ctx.fillStyle = css("--axis-label");
    ctx.fillText(ends.x0, x(x0), HEIGHT - 8);
    ctx.fillText(ends.x1, x(x1), HEIGHT - 8);
    ctx.textAlign = "left";
    ctx.fillText(ends.y1, 0, y(y1) + 4);
    ctx.fillText(ends.y0, 0, y(y0) + 4);
  });
  return (
    <canvas
      ref={canvas}
      class="stats-plot"
      style={{ height: `${HEIGHT}px` }}
      role="img"
      aria-label={t("sheet.stats.scatter")}
    />
  );
}

export default function SheetStatsDialog(props: { request: StatsRequest; onClose: () => void }) {
  const [mode, setMode] = createSignal(props.request.mode);
  const [model, setModel] = createSignal<Model>("linear");
  const [problem, setProblem] = createSignal<string>();
  const range = props.request.range;
  const whole = bounds(parseSelection(range)!);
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
  // Fra en regresjon er det y-verdiene man vanligvis vil se på for seg.
  const [part, setPart] = createSignal(
    props.request.part ??
      (props.request.mode === "two" ? (columns[columns.length - 1]?.range ?? range) : range),
  );

  const [one] = createResource(
    () => (mode() === "one" ? { at: revision(), range: part() } : false),
    (source) => sheetApi.statsOne(source.range),
  );
  const [two] = createResource(
    () => (mode() === "two" ? { at: revision(), model: model() } : false),
    (source) => sheetApi.regression(range, source.model),
  );
  const result = <T,>(reply: { status: "ok"; result: T } | { status: "error" } | undefined) =>
    reply?.status === "ok" ? reply.result : undefined;
  const failure = () => {
    const reply = mode() === "one" ? one.latest : two.latest;
    return reply?.status === "error" ? errorText(reply.error) : problem();
  };

  async function toGraphics() {
    const points = result(two.latest)?.points;
    if (!points) return;
    const reply = await change(sheetApi.toGraphics(range, model()));
    if (reply?.status === "ok") {
      props.onClose();
      void showCopied(reply.result, points);
    } else if (reply) setProblem(errorText(reply.error));
  }

  return (
    <Dialog title={t("sheet.stats.title", { range })} onCancel={props.onClose}>
      <div class="stats">
        <div class="stats-modes" role="group" aria-label={t("sheet.stats.kind")}>
          <button type="button" aria-pressed={mode() === "one"} onClick={() => setMode("one")}>
            {t("sheet.stats.one")}
          </button>
          <button
            type="button"
            aria-pressed={mode() === "two"}
            disabled={!paired}
            aria-describedby={paired ? undefined : "stats-needs-two"}
            onClick={() => setMode("two")}
          >
            {t("sheet.stats.two")}
          </button>
        </div>
        <Show when={!paired}>
          <p class="hint" id="stats-needs-two">
            {t("flow.regressionNeedsTwo")}
          </p>
        </Show>
        <Show when={mode() === "one" && columns.length > 0}>
          <label class="stats-model">
            {t("sheet.stats.data")}
            <select value={part()} onChange={(e) => setPart(e.currentTarget.value)}>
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
          <p class="hint">{t("flow.mixedColumns")}</p>
        </Show>
        <Show when={mode() === "two"}>
          <label class="stats-model">
            {t("sheet.stats.model")}
            <select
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
        <Show when={mode() === "one" && result(one.latest)}>
          {(stats) => (
            <>
              <dl class="stats-values">
                <For each={stats().rows}>
                  {(row) => (
                    <div data-stat={row.key}>
                      <dt>{t(`sheet.stat.${row.key}` as Key)}</dt>
                      <dd>{row.value}</dd>
                    </div>
                  )}
                </For>
              </dl>
              <Distribution stats={stats()} />
            </>
          )}
        </Show>
        <Show when={mode() === "two" && result(two.latest)}>
          {(fit) => (
            <>
              <p class="stats-formula" data-formula={fit().formula.text}>
                <Formula latex={fit().formula.latex} text={fit().formula.text} />
              </p>
              <p class="stats-r2">R² = {fit().r2}</p>
              <Scatter fit={fit()} />
            </>
          )}
        </Show>
        <div class="actions">
          <button type="button" onClick={props.onClose}>
            {t("common.close")}
          </button>
          <Show when={mode() === "two"}>
            <button
              type="button"
              class="primary"
              disabled={!result(two.latest)}
              onClick={() => void toGraphics()}
            >
              {t("sheet.stats.toGraphics")}
            </button>
          </Show>
        </div>
      </div>
    </Dialog>
  );
}
