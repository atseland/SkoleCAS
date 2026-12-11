// Grafen over en fordeling: stolper eller tetthetskurve med skravert intervall. Tallene kommer
// ferdig regnet ut fra Rust; her tegnes de bare.
import { createEffect, createSignal, onSettled, Show } from "solid-js";
import { t } from "../i18n";
import type { Bar, Chart, Sample, Tick } from "../probability";
import { colors } from "../theme";
import { cssColors, fitCanvas } from "../canvas";

interface Props {
  chart: Chart | undefined;
  discrete: boolean;
  cumulative: boolean;
  describedBy: string;
  /** Teksten i klammen over intervallet, f.eks. «P(X ≤ 3) = 0.171875». */
  label?: string;
  /** Teksten under x-aksen. */
  axis: string;
  /** Piltast på grafen: flytt en grense (`shift` velger den nedre). */
  onMove: (shift: boolean, direction: number) => void;
}

const MARGIN = { left: 64, right: 24, top: 40, bottom: 60 };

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

/** Delestrekene fra Rust, tynnet ut når lerretet er for smalt til alle merkene. */
function spaced(ticks: Tick[], place: (v: number) => number, gap: number) {
  if (ticks.length < 2) return ticks;
  const every = Math.max(
    1,
    Math.ceil(gap / Math.abs(place(ticks[1].value) - place(ticks[0].value))),
  );
  return ticks.filter((_, i) => i % every === 0);
}

/** Nærmeste punkt på kurven. */
function nearestSample(samples: Sample[], x: number): number {
  const at = samples.findIndex((s) => s[0] >= x);
  if (at <= 0) return at === 0 ? 0 : -1;
  return x - samples[at - 1][0] < samples[at][0] - x ? at - 1 : at;
}

function draw(
  ctx: CanvasRenderingContext2D,
  chart: Chart,
  f: Frame,
  props: Props,
  hover: number | undefined,
) {
  const color = cssColors(ctx.canvas);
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

  const mono = color("--font-mono");
  ctx.font = `14px ${mono}`;
  ctx.lineWidth = 1;
  ctx.setLineDash([]);

  // Rutenett og tall på aksene.
  ctx.textAlign = "right";
  ctx.textBaseline = "middle";
  const upward = props.cumulative ? chart.cumulativeTicks : chart.yTicks;
  for (const tick of spaced(upward, f.y, 24)) {
    ctx.strokeStyle = color("--grid");
    line(MARGIN.left, crisp(f.y(tick.value)), right, crisp(f.y(tick.value)));
    ctx.fillStyle = color("--axis-label");
    ctx.fillText(tick.label, MARGIN.left - 8, f.y(tick.value));
  }
  ctx.textAlign = "center";
  ctx.textBaseline = "top";
  // En diskret fordeling merker hver stolpe; Rust sine delestreker tynnes ut bare når det blir trangt.
  const across = props.discrete
    ? chart.bars.map((bar) => ({ value: bar.x, label: String(bar.x) }))
    : chart.xTicks;
  for (const tick of spaced(across, f.x, props.discrete ? 32 : 56)) {
    ctx.strokeStyle = color("--axis");
    line(crisp(f.x(tick.value)), base, crisp(f.x(tick.value)), base + 4);
    ctx.fillStyle = color("--ink");
    ctx.fillText(tick.label, f.x(tick.value), base + 10);
  }
  ctx.fillStyle = color("--ink");
  ctx.font = `15px ${color("--font-tekst")}`;
  ctx.fillText(props.axis, MARGIN.left + (right - MARGIN.left) / 2, base + 36);
  ctx.font = `14px ${mono}`;

  ctx.save();
  ctx.beginPath();
  ctx.rect(MARGIN.left, 0, right - MARGIN.left, base);
  ctx.clip();

  if (props.discrete) {
    const slot = (f.x(chart.stride) - f.x(0)) as number;
    // Stolpene er opptil 44 piksler brede, med luft imellom.
    const width = Math.max(1, Math.min(44, slot > 6 ? slot - Math.max(2, slot * 0.2) : slot));
    // Verdiene over stolpene vises bare når den lengste får plass uten å treffe naboen.
    const widest = Math.max(
      ...chart.bars.map((b) => ctx.measureText(props.cumulative ? b.cText : b.pText).width),
    );
    const labelled = slot >= widest + 6;
    const raised: number[] = [];
    for (const bar of chart.bars) {
      const height = base - f.y(props.cumulative ? bar.c : bar.p);
      const left = f.x(bar.x) - width / 2;
      if (bar.selected) raised.push(base - height, left, left + width);
      if (height > 0) {
        // Utvalget er fylt; resten har bare kant, så de skilles på mer enn farge.
        ctx.fillStyle = color(bar.selected ? "--matte" : "--papir");
        ctx.strokeStyle = color(bar.selected ? "--matte" : "--kontur");
        ctx.lineWidth = 1.5;
        const radius = Math.min(4, width / 2, height);
        ctx.beginPath();
        ctx.roundRect(left + 0.75, base - height + 0.75, width - 1.5, height - 0.75, [
          radius,
          radius,
          0,
          0,
        ]);
        ctx.fill();
        ctx.stroke();
      }
      if (labelled) {
        ctx.fillStyle = color("--blekk-dempet");
        ctx.textAlign = "center";
        ctx.textBaseline = "alphabetic";
        ctx.fillText(props.cumulative ? bar.cText : bar.pText, f.x(bar.x), base - height - 8);
      }
    }
    // Klammen over de valgte stolpene, med uttrykket over seg.
    if (raised.length > 0 && props.label) {
      let top = Infinity;
      let from = Infinity;
      let to = -Infinity;
      for (let i = 0; i < raised.length; i += 3) {
        top = Math.min(top, raised[i]);
        from = Math.min(from, raised[i + 1]);
        to = Math.max(to, raised[i + 2]);
      }
      const y = Math.max(34, top - (labelled ? 44 : 24));
      ctx.strokeStyle = color("--blekk");
      ctx.lineWidth = 2;
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(from, y + 10);
      ctx.lineTo(from, y);
      ctx.lineTo(to, y);
      ctx.lineTo(to, y + 10);
      ctx.stroke();
      ctx.lineCap = "butt";
      ctx.font = `19px ${color("--font-matte")}`;
      const text = ctx.measureText(props.label);
      const middle = Math.min(
        Math.max((from + to) / 2, MARGIN.left + text.width / 2 + 8),
        right - text.width / 2 - 8,
      );
      ctx.fillStyle = color("--flate");
      ctx.fillRect(middle - text.width / 2 - 8, y - 32, text.width + 16, 26);
      ctx.fillStyle = color("--blekk");
      ctx.textAlign = "center";
      ctx.textBaseline = "alphabetic";
      ctx.fillText(props.label, middle, y - 12);
      ctx.font = `14px ${mono}`;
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

export default function ProbabilityChart(props: Props) {
  let host!: HTMLDivElement;
  let canvas!: HTMLCanvasElement;
  const [size, setSize] = createSignal({ width: 0, height: 0 });
  /** x-verdien pekeren står over. */
  const [hover, setHover] = createSignal<number>();

  onSettled(() => {
    const observer = new ResizeObserver(() =>
      setSize({ width: host.clientWidth, height: host.clientHeight }),
    );
    observer.observe(host);
    return () => observer.disconnect();
  });

  createEffect(
    () => {
      colors();
      // Verdiene `draw` leser, som vanlige verdier: tegningen kjører utenfor sporingen.
      const shown: Props = {
        chart: props.chart,
        discrete: props.discrete,
        cumulative: props.cumulative,
        describedBy: props.describedBy,
        label: props.label,
        axis: props.axis,
        onMove: props.onMove,
      };
      return { size: size(), shown, hover: hover() };
    },
    ({ size: { width, height }, shown, hover }) => {
      const chart = shown.chart;
      const { ctx } = fitCanvas(canvas, width, height);
      if (!ctx || !chart || width < 80 || height < 60) return;
      draw(ctx, chart, frame(chart, shown.cumulative, width, height), shown, hover);
    },
  );

  function point(event: PointerEvent) {
    const chart = props.chart;
    if (!chart) return;
    const box = canvas.getBoundingClientRect();
    const share =
      (event.clientX - box.left - MARGIN.left) / (box.width - MARGIN.left - MARGIN.right);
    if (share < 0 || share > 1) {
      setHover(undefined);
      return;
    }
    const x = chart.xMin + share * (chart.xMax - chart.xMin);
    if (!props.discrete) {
      setHover(x);
      return;
    }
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
    return chart.readouts[nearestSample(chart.curve, at)];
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
