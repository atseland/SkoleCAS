// «Lettlest»: en figur tegnet på nytt av dataene fra matplotlib (linjer og punktsett, aksegrenser og
// titler), med tykkere linjer, egne farger, strektyper og merker per serie, større tekst og navn ved
// kurvene. Tallene og aksene er de samme som i originalen; originalen (PNG) er det som kopieres og
// lagres. Figurer som ikke bare er linjer og punkter (søyler, kaker, flere akser) tegnes ikke på
// nytt: `readableFigure` gir da null, og originalen vises uten merknaden.
import type { FigureData, FigureDescription } from "./runner";

export type Marker = "circle" | "square" | "triangle" | "diamond" | "cross";

export interface ReadableSeries {
  /** Fargen som CSS-verdi: et token for de to første, ellers fast farge. */
  color: string;
  /** `stroke-dasharray`, eller null for heltrukket. */
  dash: string | null;
  marker: Marker;
  /** Linjestykkene (en `M…L…`-bane per sammenhengende del); tom for punktsett. */
  paths: string[];
  /** Merkene som tegnes på kurven. */
  marks: [number, number][];
  name: string;
  /** Der navnet står ved enden av kurven: ankerpunkt og plassering. */
  label: { x: number; y: number; inside: boolean } | null;
}

export interface ReadableFigure {
  width: number;
  height: number;
  /** Skalering av tekst og streker i forhold til 640 bredde. */
  k: number;
  box: { x: number; y: number; w: number; h: number };
  xTicks: { at: number; text: string }[];
  yTicks: { at: number; text: string }[];
  title: string | null;
  xlabel: string | null;
  ylabel: string | null;
  series: ReadableSeries[];
  legend: { x: number; y: number; w: number; h: number; rows: { y: number; series: ReadableSeries }[] } | null;
}

/** Seriefargene: de to første er `py-lettlest-1` og `py-lettlest-2` (tokens); resten er fargeblindtrygge. */
const COLORS = [
  "var(--py-lettlest-1)",
  "var(--py-lettlest-2)",
  "#009e73",
  "#cc79a7",
  "#56b4e9",
  "#e69f00",
];
const MARKERS: Marker[] = ["circle", "square", "triangle", "diamond", "cross"];
const DASHES: (string | null)[] = [null, "14 8", "3 8", "14 6 3 6", "24 8"];

/** Plasseringen av aksene i figuren: matplotlibs standard (left .125, right .9, bottom .11, top .88). */
const LEFT = 0.125;
const RIGHT = 0.9;
const BOTTOM = 0.11;
const TOP = 0.88;

/** Hvor mange merker en kurve får, så merkene ikke dekker linjen. */
const MAX_MARKS = 9;
/** Flest punkter i et punktsett som tegnes på nytt; flere vises som originalen. */
const MAX_POINTS = 3000;

const minus = (text: string) => text.replace("-", "−");

/** Tallene på en akse, omtrent slik matplotlib velger dem (steg 1, 2, 2.5, 5, 10 i en tierpotens). */
export function niceTicks(lo: number, hi: number, bins: number): { values: number[]; decimals: number } {
  const span = hi - lo;
  if (!(span > 0) || !Number.isFinite(span)) return { values: [], decimals: 0 };
  const raw = span / Math.max(bins, 1);
  const magnitude = 10 ** Math.floor(Math.log10(raw));
  let step = magnitude * 10;
  for (const m of [1, 2, 2.5, 5, 10]) {
    if (m * magnitude >= raw * (1 - 1e-9)) {
      step = m * magnitude;
      break;
    }
  }
  // Antall desimaler som trengs for å skrive steget (0.5 og 2.5 trenger én, 0.25 to).
  let decimals = 0;
  while (decimals < 8 && Math.abs(step * 10 ** decimals - Math.round(step * 10 ** decimals)) > 1e-9) decimals++;
  const first = Math.ceil(lo / step - 1e-9);
  const last = Math.floor(hi / step + 1e-9);
  const values: number[] = [];
  for (let i = first; i <= last; i++) values.push(Number((i * step).toFixed(10)));
  return { values, decimals };
}

const tickText = (value: number, decimals: number) => minus(value.toFixed(decimals));

const width = (text: string, size: number) => text.length * size * 0.62;

export function readableFigure(
  w: number,
  h: number,
  data: FigureData | null,
  description: FigureDescription | null,
): ReadableFigure | null {
  const ax = description?.axes[0];
  if (!data || !data.view || !ax || description!.axes.length !== 1) return null;
  if (ax.bars > 0 || ax.wedges > 0) return null;
  // Bare lineære akser i vanlig retning tegnes på nytt; log-akser, polar og snudde akser vises som originalen.
  if ((ax.xscale ?? "linear") !== "linear" || (ax.yscale ?? "linear") !== "linear") return null;
  if (ax.xlim[0] > ax.xlim[1] || ax.ylim[0] > ax.ylim[1]) return null;
  // Svært mange punkter blir ikke lesbare som SVG; da vises originalen.
  if (data.series.some((s) => s.kind !== "line" && s.points.length > MAX_POINTS)) return null;
  const { xmin, xmax, ymin, ymax } = data.view;
  if (!(xmax > xmin) || !(ymax > ymin)) return null;

  const k = w / 640;
  const box = { x: w * LEFT, y: h * (1 - TOP), w: w * (RIGHT - LEFT), h: h * (TOP - BOTTOM) };
  const sx = (x: number) => box.x + ((x - xmin) / (xmax - xmin)) * box.w;
  const sy = (y: number) => box.y + box.h - ((y - ymin) / (ymax - ymin)) * box.h;

  const xt = niceTicks(xmin, xmax, 9);
  const yt = niceTicks(ymin, ymax, 8);

  const series: ReadableSeries[] = data.series.map((item, i) => {
    const line = item.kind === "line";
    const points = item.points;
    const marks: [number, number][] = [];
    const paths: string[] = [];
    const real = points.filter((p): p is [number, number] => p !== null);
    if (line) {
      let current = "";
      for (const p of points) {
        if (p === null) {
          if (current) paths.push(current);
          current = "";
          continue;
        }
        current += `${current ? "L" : "M"}${sx(p[0]).toFixed(1)} ${sy(p[1]).toFixed(1)}`;
      }
      if (current) paths.push(current);
    }
    // Merkene på en kurve tynnes ut; et punktsett beholder alle punktene, ellers endres formen.
    const step = line ? Math.max(1, Math.ceil(real.length / MAX_MARKS)) : 1;
    // Hver serie begynner på sin egen plass, så merkene på to kurver ikke havner oppå hverandre.
    for (let j = line ? (i * Math.floor(step / 2)) % step : 0; j < real.length; j += step) {
      const [x, y] = real[j];
      if (x >= xmin && x <= xmax && y >= ymin && y <= ymax) marks.push([sx(x), sy(y)]);
    }
    let label: ReadableSeries["label"] = null;
    const end = line ? real[real.length - 1] : undefined;
    if (item.name && end) {
      const fits = width(item.name, 22 * k) < w - (box.x + box.w) - 12 * k;
      label = fits ? { x: box.x + box.w + 8 * k, y: sy(end[1]) + 8 * k, inside: false } : { x: box.x + box.w - 8 * k, y: sy(end[1]) - 12 * k, inside: true };
    }
    return {
      color: COLORS[i % COLORS.length],
      dash: line ? DASHES[i % DASHES.length] : null,
      marker: MARKERS[i % MARKERS.length],
      paths,
      marks,
      name: item.name,
      label,
    };
  });

  // Navn ved kurvene som ellers ville stå oppå hverandre, skyves fra hverandre.
  const outside = series.filter((s) => s.label && !s.label.inside).sort((a, b) => a.label!.y - b.label!.y);
  for (let i = 1; i < outside.length; i++) {
    const gap = 26 * k;
    if (outside[i].label!.y - outside[i - 1].label!.y < gap) outside[i].label!.y = outside[i - 1].label!.y + gap;
  }

  let legend: ReadableFigure["legend"] = null;
  const named = series.filter((s) => s.name);
  if (ax.legend && named.length > 0) {
    const row = 26 * k;
    const lw = Math.max(...named.map((s) => width(s.name, 18 * k))) + 70 * k;
    const lh = named.length * row + 10 * k;
    // Hjørnet med færrest punkter, omtrent som `loc="best"`.
    const corners = [
      { x: box.x + 7 * k, y: box.y + 7 * k },
      { x: box.x + box.w - lw - 7 * k, y: box.y + 7 * k },
      { x: box.x + 7 * k, y: box.y + box.h - lh - 7 * k },
      { x: box.x + box.w - lw - 7 * k, y: box.y + box.h - lh - 7 * k },
    ];
    const hits = (c: { x: number; y: number }) =>
      data.series.reduce(
        (sum, item) =>
          sum +
          item.points.filter((p) => {
            if (!p) return false;
            const x = sx(p[0]);
            const y = sy(p[1]);
            return x >= c.x && x <= c.x + lw && y >= c.y && y <= c.y + lh;
          }).length,
        0,
      );
    const best = corners.reduce((a, b) => (hits(b) < hits(a) ? b : a));
    legend = {
      x: best.x,
      y: best.y,
      w: lw,
      h: lh,
      rows: named.map((s, i) => ({ y: best.y + 5 * k + row * i + row / 2, series: s })),
    };
  }

  return {
    width: w,
    height: h,
    k,
    box,
    xTicks: xt.values.map((v) => ({ at: sx(v), text: tickText(v, xt.decimals) })),
    yTicks: yt.values.map((v) => ({ at: sy(v), text: tickText(v, yt.decimals) })),
    title: ax.title ?? null,
    xlabel: ax.xlabel ?? null,
    ylabel: ax.ylabel ?? null,
    series,
    legend,
  };
}
