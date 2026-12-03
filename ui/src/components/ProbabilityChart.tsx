// Grafen over en fordeling: stolper eller tetthetskurve med skravert intervall. Tallene kommer
// ferdig regnet ut fra Rust; her tegnes de bare.
import { createEffect, createSignal, onCleanup, onMount, Show } from "solid-js";
import { t } from "../i18n";
import type { Bar, Chart, Sample } from "../probability";
import { colors } from "../theme";

interface Props {
  chart: Chart | undefined;
  discrete: boolean;
  cumulative: boolean;
  describedBy: string;
  /** Piltast på grafen: flytt en grense (`shift` velger den nedre). */
  onMove: (shift: boolean, direction: number) => void;
}

const MARGIN = { left: 56, right: 14, top: 14, bottom: 30 };

interface Frame {
  width: number;
  height: number;
  x: (v: number) => number;
  y: (v: number) => number;
  top: number;
}

function frame(chart: Chart, cumulative: boolean, width: number, height: number): Frame {
  const top = cumulative ? 1.05 : chart.yMax;
  const w = width - MARGIN.left - MARGIN.right;
  const h = height - MARGIN.top - MARGIN.bottom;
  return {
    width,
    height,
    top,
    x: (v) => MARGIN.left + (w * (v - chart.xMin)) / (chart.xMax - chart.xMin),
    y: (v) => MARGIN.top + h * (1 - v / top),
  };
}

/** Pene delestreker: 1, 2 eller 5 ganger en tierpotens. */
function ticks(from: number, to: number, count: number, whole: boolean) {
  const raw = (to - from) / Math.max(1, count);
  const unit = 10 ** Math.floor(Math.log10(raw));
  let step = unit * ([1, 2, 5, 10].find((m) => m * unit >= raw) ?? 10);
  if (whole) step = Math.max(1, Math.round(step));
  const decimals = Math.min(12, Math.max(0, -Math.floor(Math.log10(step))));
  const out: { value: number; label: string }[] = [];
  for (let i = Math.ceil(from / step - 1e-9); i * step <= to + step * 1e-9; i++) {
    const value = i * step;
    const large = Math.abs(value) >= 1e7;
    out.push({ value, label: large ? value.toExponential(2) : value.toFixed(decimals) });
  }
  return out;
}

/** Verdien på kurven i `x`, mellom de nærmeste punktene. */
function interpolate(samples: Sample[], x: number): Sample | undefined {
  const at = samples.findIndex((s) => s[0] >= x);
  if (at <= 0) return at === 0 ? samples[0] : undefined;
  const [left, right] = [samples[at - 1], samples[at]];
  const w = (x - left[0]) / (right[0] - left[0] || 1);
  return [x, left[1] + w * (right[1] - left[1]), left[2] + w * (right[2] - left[2])];
}

function draw(
  ctx: CanvasRenderingContext2D,
  chart: Chart,
  f: Frame,
  props: Props,
  hover: number | undefined,
) {
  const css = getComputedStyle(ctx.canvas);
  const color = (name: string) => css.getPropertyValue(name).trim() || css.color;
  const value = (s: Sample) => (props.cumulative ? s[2] : s[1]);
  const base = f.y(0);
  const right = f.width - MARGIN.right;
  const line = (x1: number, y1: number, x2: number, y2: number) => {
    ctx.beginPath();
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
    ctx.stroke();
  };
  const path = (samples: Sample[]) => {
    ctx.beginPath();
    samples.forEach((s, i) => {
      const point = [f.x(s[0]), f.y(value(s))] as const;
      if (i === 0) ctx.moveTo(...point);
      else ctx.lineTo(...point);
    });
  };
  /** Midt i en piksel, så tynne streker blir skarpe. */
  const crisp = (v: number) => Math.round(v) + 0.5;

  ctx.font = `12px ${css.fontFamily}`;
  ctx.lineWidth = 1;
  ctx.setLineDash([]);

  // Rutenett og tall på aksene.
  ctx.textAlign = "right";
  ctx.textBaseline = "middle";
  for (const tick of ticks(0, f.top, Math.floor((base - MARGIN.top) / 48), false)) {
    ctx.strokeStyle = color("--grid");
    line(MARGIN.left, crisp(f.y(tick.value)), right, crisp(f.y(tick.value)));
    ctx.fillStyle = color("--axis-label");
    ctx.fillText(tick.label, MARGIN.left - 8, f.y(tick.value));
  }
  ctx.textAlign = "center";
  ctx.textBaseline = "top";
  const across = Math.floor((right - MARGIN.left) / 64);
  for (const tick of ticks(chart.xMin, chart.xMax, across, props.discrete)) {
    ctx.strokeStyle = color("--axis");
    line(crisp(f.x(tick.value)), base, crisp(f.x(tick.value)), base + 4);
    ctx.fillStyle = color("--axis-label");
    ctx.fillText(tick.label, f.x(tick.value), base + 8);
  }

  ctx.save();
  ctx.beginPath();
  ctx.rect(MARGIN.left, 0, right - MARGIN.left, base);
  ctx.clip();

  if (props.discrete) {
    const slot = (f.x(chart.stride) - f.x(0)) as number;
    // To piksler luft mellom stolpene når det er plass.
    const width = Math.max(1, Math.min(48, slot > 6 ? slot - Math.max(2, slot * 0.2) : slot));
    for (const bar of chart.bars) {
      const height = base - f.y(props.cumulative ? bar.c : bar.p);
      if (height <= 0) continue;
      ctx.fillStyle = color(bar.selected ? "--accent" : "--probability-rest");
      ctx.beginPath();
      const radius = Math.min(4, width / 2, height);
      ctx.roundRect(f.x(bar.x) - width / 2, base - height, width, height, [radius, radius, 0, 0]);
      ctx.fill();
      // --- a11y --- Utvalget har skravur og kontur, så det ikke bare skilles på farge.
      if (bar.selected) mark(ctx, color("--surface"), color("--ink"));
    }
  } else {
    if (chart.shade.length > 1) {
      path(chart.shade);
      ctx.lineTo(f.x(chart.shade[chart.shade.length - 1][0]), base);
      ctx.lineTo(f.x(chart.shade[0][0]), base);
      ctx.closePath();
      ctx.fillStyle = color("--accent");
      ctx.globalAlpha = 0.3;
      ctx.fill();
      ctx.globalAlpha = 1;
      // --- a11y ---
      mark(ctx, color("--accent"));
      ctx.strokeStyle = color("--accent");
      for (const s of [chart.shade[0], chart.shade[chart.shade.length - 1]]) {
        line(f.x(s[0]), base, f.x(s[0]), f.y(value(s)));
      }
    }
    path(chart.curve);
    ctx.strokeStyle = color("--accent");
    ctx.lineWidth = 2;
    ctx.lineJoin = "round";
    ctx.stroke();
  }

  if (chart.approximation.length > 0) {
    path(chart.approximation);
    ctx.strokeStyle = color("--obj-2");
    ctx.lineWidth = 2;
    ctx.setLineDash([6, 4]);
    ctx.stroke();
    ctx.setLineDash([]);
  }

  if (hover !== undefined) {
    ctx.strokeStyle = color("--muted");
    ctx.lineWidth = 1;
    ctx.setLineDash([3, 3]);
    line(crisp(f.x(hover)), MARGIN.top, crisp(f.x(hover)), base);
    ctx.setLineDash([]);
  }
  ctx.restore();

  ctx.strokeStyle = color("--axis");
  ctx.lineWidth = 1;
  line(MARGIN.left, crisp(base), right, crisp(base));
}

// --- a11y ---
/** Avstanden mellom strekene i skravuren. */
const HATCH = 6;

/** Skravér den gjeldende banen på skrå, og tegn eventuelt en kontur rundt den. */
function mark(ctx: CanvasRenderingContext2D, hatch: string, outline?: string) {
  const { width, height } = ctx.canvas;
  // Konturen først: skravuren bygger en ny bane.
  if (outline) {
    ctx.strokeStyle = outline;
    ctx.lineWidth = 1;
    ctx.stroke();
  }
  ctx.save();
  ctx.clip();
  ctx.beginPath();
  for (let x = -height; x < width; x += HATCH) {
    ctx.moveTo(x, height);
    ctx.lineTo(x + height, 0);
  }
  ctx.strokeStyle = hatch;
  ctx.lineWidth = 1;
  ctx.stroke();
  ctx.restore();
}

const short = (v: number) => String(Number(v.toPrecision(4)));

export default function ProbabilityChart(props: Props) {
  let host!: HTMLDivElement;
  let canvas!: HTMLCanvasElement;
  const [size, setSize] = createSignal({ width: 0, height: 0 });
  /** x-verdien pekeren står over. */
  const [hover, setHover] = createSignal<number>();

  onMount(() => {
    const observer = new ResizeObserver(() =>
      setSize({ width: host.clientWidth, height: host.clientHeight }),
    );
    observer.observe(host);
    onCleanup(() => observer.disconnect());
  });

  createEffect(() => {
    colors();
    const { width, height } = size();
    const chart = props.chart;
    const ratio = window.devicePixelRatio || 1;
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    const ctx = canvas.getContext("2d");
    if (!ctx || !chart || width < 80 || height < 60) return;
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    draw(ctx, chart, frame(chart, props.cumulative, width, height), props, hover());
  });

  function point(event: PointerEvent) {
    const chart = props.chart;
    if (!chart) return;
    const box = canvas.getBoundingClientRect();
    const share =
      (event.clientX - box.left - MARGIN.left) / (box.width - MARGIN.left - MARGIN.right);
    if (share < 0 || share > 1) return setHover(undefined);
    const x = chart.xMin + share * (chart.xMax - chart.xMin);
    if (!props.discrete) return setHover(x);
    const nearest = chart.bars.reduce<Bar | undefined>(
      (best, bar) => (!best || Math.abs(bar.x - x) < Math.abs(best.x - x) ? bar : best),
      undefined,
    );
    setHover(nearest?.x);
  }

  const readout = () => {
    const at = hover();
    const chart = props.chart;
    if (at === undefined || !chart) return;
    if (props.discrete) {
      const bar = chart.bars.find((b) => b.x === at);
      return bar && `x = ${bar.x}:  P(X = x) = ${bar.pText}   P(X ≤ x) = ${bar.cText}`;
    }
    const s = interpolate(chart.curve, at);
    return s && `x = ${short(s[0])}:  f(x) = ${short(s[1])}   P(X ≤ x) = ${short(s[2])}`;
  };

  return (
    <figure class="probability-figure">
      <Show when={(props.chart?.approximation.length ?? 0) > 0}>
        <ul class="probability-legend">
          <li>
            <span class="swatch" /> {t("probability.legend.exact")}
          </li>
          <li>
            <span class="swatch dashed" /> {t("probability.legend.normal")}
          </li>
        </ul>
      </Show>
      <div ref={host} class="probability-canvas">
        <canvas
          ref={canvas}
          tabindex="0"
          role="img"
          aria-label={t("probability.chart")}
          aria-describedby={props.describedBy}
          onPointerMove={point}
          onPointerLeave={() => setHover(undefined)}
          onKeyDown={(e) => {
            const direction = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
            if (!direction) return;
            e.preventDefault();
            props.onMove(e.shiftKey, direction);
          }}
        />
        <Show when={readout()}>{(text) => <p class="probability-readout">{text()}</p>}</Show>
      </div>
      <figcaption class="probability-help">
        {t("probability.keys")}
        <Show when={(props.chart?.stride ?? 1) > 1}>
          {" "}
          {t("probability.stride", { k: props.chart!.stride })}
        </Show>
      </figcaption>
    </figure>
  );
}
