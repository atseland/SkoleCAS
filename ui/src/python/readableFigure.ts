// «Lettlest»: figuren fra Python tegnet på nytt av det matplotlib har lagt ut (`FigureLayout`, laget i
// skolepy_mpl.py), tilpasset universell utforming: fargeblindtrygge farger, strektyper og merker per
// serie, skravur på søyler og kakebiter, tykkere strek og større tekst. Lettlest viser samme figurtype
// som Python laget, flytter ikke det matplotlib har plassert (ramme, akser, tall, forklaring, tekster)
// og legger ikke til innhold (heller ikke navn ved kurvene). Originalen (PNG) er det som kopieres og lagres. Figurer med flere
// uavhengige akser, polare akser og akseskalaer utenom lineær og logaritmisk tegnes ikke på nytt:
// `readableFigure` gir da null, og originalen vises uten merknaden.
import type { FigureLayout, LayoutAxes, LayoutTick } from "./protocol";

export type Marker = "circle" | "square" | "triangle" | "diamond" | "cross";

/** Fyll med farge og eventuelt skravur (indeks inn i `PATTERNS` i PythonFigure). */
export interface Fill {
  color: string;
  pattern: number | null;
}

export interface ReadableSeries {
  /** Fargen som CSS-verdi: et token for de to første, ellers fast farge. */
  color: string;
  /** Fargen til tekst (aksetall og aksetittel): minst 4,5:1 mot hvitt. */
  ink: string;
  /** `stroke-dasharray`, eller null for heltrukket. */
  dash: string | null;
  marker: Marker;
  /** Linjestykkene (en `M…L…`-bane per sammenhengende del); tom for punktsett. */
  paths: string[];
  /** Merkene som tegnes på kurven. */
  marks: [number, number][];
  name: string;
  /** Punktsett: alle punktene som én bane, med matplotlibs form og størrelse. */
  scatter: {
    ds: string[];
    filled: boolean;
    glyph: string;
    alpha: number;
    edge: boolean;
    edgeWidth: number;
  } | null;
}

export interface PieceText {
  t: string;
  /** Hevet skrift (eksponent). */
  sup: boolean;
}

export interface ReadableTick {
  at: number;
  label: PieceText[];
  minor: boolean;
}

export interface ReadableYAxis {
  side: "left" | "right";
  ticks: ReadableTick[];
  title: string | null;
  titleX: number;
  /** Farge på tall og tittel; svart når figuren har én y-akse. */
  ink: string;
  /** Merket foran tittelen (to y-akser), så tittelen kan kobles til kurven. */
  glyph: { marker: Marker; color: string } | null;
  offset: string;
}

export type LegendGlyph = { kind: "series"; series: ReadableSeries } | { kind: "fill"; fill: Fill };

export interface ReadableFigure {
  width: number;
  height: number;
  /** Lerretet som vises: figuren pluss marg der større tekst trenger plass. */
  view: { x: number; y: number; w: number; h: number };
  xlabelY: number;
  /** Skalering av tekst og streker i forhold til 640 bredde. */
  k: number;
  box: { x: number; y: number; w: number; h: number };
  /** Hvilke sider av rammen som tegnes. */
  spines: { left: boolean; right: boolean; top: boolean; bottom: boolean };
  grid: string;
  xTicks: ReadableTick[];
  xSide: "bottom" | "top";
  xOffset: string;
  yAxes: ReadableYAxis[];
  title: string | null;
  xlabel: string | null;
  series: ReadableSeries[];
  bars: { x: number; y: number; w: number; h: number; fill: Fill }[];
  wedges: { d: string; fill: Fill }[];
  texts: { x: number; y: number; text: string; anchor: "start" | "middle" | "end"; dy: number }[];
  legend: {
    x: number;
    y: number;
    w: number;
    h: number;
    rows: { y: number; name: string; glyph: LegendGlyph }[];
  } | null;
}

/** Seriefargene: de to første er `py-lettlest-1` og `py-lettlest-2` (tokens); resten er fargeblindtrygge.
 *  `ink` er en variant med minst 4,5:1 mot hvitt, til aksetall og aksetitler. */
const COLORS: { color: string; ink: string }[] = [
  { color: "var(--py-lettlest-1)", ink: "var(--py-lettlest-1)" },
  { color: "var(--py-lettlest-2)", ink: "var(--py-lettlest-2-tekst)" },
  { color: "#009e73", ink: "#008662" },
  { color: "#cc79a7", ink: "#a36186" },
  { color: "#56b4e9", ink: "#3b7ca1" },
  { color: "#e69f00", ink: "#9c6c00" },
];
const MARKERS: Marker[] = ["circle", "square", "triangle", "diamond", "cross"];
const DASHES: (string | null)[] = [null, "14 8", "3 8", "14 6 3 6", "24 8"];
/** Antall skravurmønstre i PythonFigure; med seks farger gir det 30 ulike kombinasjoner. */
export const PATTERN_COUNT = 5;

/** Hvor mange merker en kurve får, så merkene ikke dekker linjen. */
const MAX_MARKS = 9;
/** Flest punkter i punktsettene til sammen som tegnes på nytt; flere vises som originalen. Hvert punkt er
 *  ca. 90 tegn bane, så taket holder banen under 2 MB. */
const MAX_POINTS = 20000;
/** Flest gjennomsiktige punkter; hvert er et eget element i SVG-en. */
const MAX_ALPHA_POINTS = 10000;
/** Flest punkter i et punktsett som får tynn hvit kant; flere tette punkter blir et hvitt hull i midten. */
const MAX_EDGE_POINTS = 500;

const minus = (text: string) => text.replace("-", "−");

const textWidth = (text: string, size: number) => text.length * size * 0.62;

/** Tekst fra matplotlib med eksponenter («$\mathdefault{10^{-2}}$») som deler med og uten hevet skrift. */
export function pieces(text: string): PieceText[] {
  const plain = text
    .replace(/\$/g, "")
    .replace(/\\mathdefault/g, "")
    .replace(/\\times/g, "×")
    .replace(/\\,/g, " ");
  const out: PieceText[] = [];
  const re = /\^\{([^{}]*)\}/g;
  let last = 0;
  for (let m = re.exec(plain); m; m = re.exec(plain)) {
    if (m.index > last)
      out.push({ t: plain.slice(last, m.index).replace(/[{}]/g, ""), sup: false });
    out.push({ t: minus(m[1]), sup: true });
    last = m.index + m[0].length;
  }
  if (last < plain.length) out.push({ t: plain.slice(last).replace(/[{}]/g, ""), sup: false });
  return out.filter((p) => p.t);
}

const pieceWidth = (label: PieceText[], size: number) =>
  label.reduce((sum, p) => sum + textWidth(p.t, p.sup ? size * 0.7 : size), 0);

/** Posisjon langs aksen som andel 0…1 (NaN når verdien ikke finnes på aksen, som 0 på en log-akse). */
function scaleOf(kind: string, lo: number, hi: number): ((v: number) => number) | null {
  if (kind === "linear") return hi === lo ? null : (v) => (v - lo) / (hi - lo);
  if (kind === "log") {
    if (!(lo > 0) || !(hi > 0) || hi === lo) return null;
    const a = Math.log10(lo);
    const b = Math.log10(hi);
    return (v) => (v > 0 ? (Math.log10(v) - a) / (b - a) : Number.NaN);
  }
  return null;
}

const fmt = (n: number) => n.toFixed(1);

/** Banen til ett markørpunkt (matplotlib-bane, y opp) skalert til `size` piksler og flyttet til (cx, cy). */
function markerPath(
  marker: { vertices: [number, number][]; codes: number[] | null },
  cx: number,
  cy: number,
  size: number,
): string {
  const v = marker.vertices;
  const pt = (i: number) => `${fmt(cx + v[i][0] * size)} ${fmt(cy - v[i][1] * size)}`;
  const codes = marker.codes ?? v.map((_, i) => (i === 0 ? 1 : 2));
  let d = "";
  for (let i = 0; i < codes.length; i++) {
    switch (codes[i]) {
      case 1:
        d += `M${pt(i)}`;
        break;
      case 2:
        d += `L${pt(i)}`;
        break;
      case 3:
        d += `Q${pt(i)} ${pt(i + 1)}`;
        i += 1;
        break;
      case 4:
        d += `C${pt(i)} ${pt(i + 1)} ${pt(i + 2)}`;
        i += 2;
        break;
      case 79:
        d += "Z";
        break;
    }
  }
  return d;
}

const markerFilled = (marker: { codes: number[] | null }) => marker.codes?.includes(79) ?? false;

export function readableFigure(layout: FigureLayout | null): ReadableFigure | null {
  if (!layout || layout.axes.length === 0) return null;
  const w = layout.width;
  const h = layout.height;
  const first = layout.axes[0];
  const xs = scaleOf(first.xscale, first.xlim[0], first.xlim[1]);
  if (!xs) return null;
  const yScales = layout.axes.map((a) => scaleOf(a.yscale, a.ylim[0], a.ylim[1]));
  const ys = yScales.filter((s) => s !== null);
  if (ys.length < yScales.length) return null;
  const totalPoints = layout.axes.reduce(
    (sum, a) => sum + a.scatters.reduce((s, c) => s + c.points.length, 0),
    0,
  );
  if (totalPoints > MAX_POINTS) return null;
  const sets = layout.axes.flatMap((a) => a.scatters);
  // Fargekart og ulike farger eller størrelser per punkt kan ikke vises med én farge uten å miste data.
  if (sets.some((set) => !set.uniform)) return null;
  // Gjennomsiktige punkter må være egne elementer for å legge seg oppå hverandre som i matplotlib.
  if (
    sets.filter((set) => set.alpha < 1).reduce((sum, set) => sum + set.points.length, 0) >
    MAX_ALPHA_POINTS
  )
    return null;

  const k = w / 640;
  const [bx0, by0, bx1, by1] = first.box;
  const box = { x: bx0, y: by0, w: bx1 - bx0, h: by1 - by0 };
  if (!(box.w > 0) || !(box.h > 0)) return null;
  const sx = (x: number) => box.x + xs(x) * box.w;
  const syOf = (a: number) => (y: number) => box.y + box.h - ys[a](y) * box.h;
  const clampPx = (v: number) =>
    Number.isNaN(v)
      ? -4 * Math.max(w, h)
      : Math.max(-4 * Math.max(w, h), Math.min(5 * Math.max(w, h), v));

  const series: ReadableSeries[] = [];
  const bars: ReadableFigure["bars"] = [];
  const wedges: ReadableFigure["wedges"] = [];
  const texts: ReadableFigure["texts"] = [];
  /** Det som kan stå i forklaringen, i den rekkefølgen matplotlib har dem. */
  const candidates: { name: string | null; glyph: LegendGlyph; used: boolean }[] = [];
  /** Pikselpunktene til hver serie, til valget av hjørne for forklaringen. */
  const allPoints: [number, number][] = [];
  const axisSeries: ReadableSeries[][] = layout.axes.map(() => []);
  let index = 0;

  layout.axes.forEach((ax, a) => {
    const sy = syOf(a);
    for (const line of ax.lines) {
      const i = index++;
      const paths: string[] = [];
      let current = "";
      const real: [number, number][] = [];
      for (const p of line.points) {
        const px = p === null ? Number.NaN : sx(p[0]);
        const py = p === null ? Number.NaN : sy(p[1]);
        if (p === null || Number.isNaN(px) || Number.isNaN(py)) {
          if (current) paths.push(current);
          current = "";
          continue;
        }
        current += `${current ? "L" : "M"}${fmt(px)} ${fmt(py)}`;
        real.push([px, py]);
        allPoints.push([px, py]);
      }
      if (current) paths.push(current);
      const step = Math.max(1, Math.ceil(real.length / MAX_MARKS));
      const marks: [number, number][] = [];
      // Hver serie begynner på sin egen plass, så merkene på to kurver ikke havner oppå hverandre.
      for (let j = (i * Math.floor(step / 2)) % step; j < real.length; j += step) {
        const [x, y] = real[j];
        if (x >= box.x && x <= box.x + box.w && y >= box.y && y <= box.y + box.h)
          marks.push([x, y]);
      }
      const s = baseSeries(i, line.name ?? "");
      s.paths = paths;
      s.marks = marks;
      series.push(s);
      axisSeries[a].push(s);
      candidates.push({ name: line.name, glyph: { kind: "series", series: s }, used: false });
    }
    for (const set of ax.scatters) {
      const i = index++;
      const s = baseSeries(i, set.name ?? "");
      const pxPerPoint = layout.dpi / 72;
      const filled = markerFilled(set.marker);
      const parts: string[] = [];
      for (const [x, y, area] of set.points) {
        const px = sx(x);
        const py = sy(y);
        if (Number.isNaN(px) || Number.isNaN(py)) continue;
        allPoints.push([px, py]);
        if (
          px < box.x - 20 ||
          px > box.x + box.w + 20 ||
          py < box.y - 20 ||
          py > box.y + box.h + 20
        )
          continue;
        parts.push(markerPath(set.marker, px, py, Math.sqrt(area) * pxPerPoint));
      }
      s.scatter = {
        ds: set.alpha < 1 ? parts : [parts.join("")],
        filled,
        glyph: markerPath(set.marker, 0, 0, 7 * k * 2),
        alpha: set.alpha,
        edge: set.alpha >= 1 && set.points.length <= MAX_EDGE_POINTS,
        edgeWidth: set.edge * pxPerPoint,
      };
      series.push(s);
      axisSeries[a].push(s);
      candidates.push({ name: set.name, glyph: { kind: "series", series: s }, used: false });
    }
    ax.bars.forEach((container) => {
      const i = index++;
      const fill: Fill = {
        color: COLORS[i % COLORS.length].color,
        pattern: i === 0 ? null : (i - 1) % PATTERN_COUNT,
      };
      for (const [x, y, rw, rh] of container.rects) {
        const x0 = clampPx(sx(x));
        const x1 = clampPx(sx(x + rw));
        const y0 = clampPx(sy(y));
        const y1 = clampPx(sy(y + rh));
        bars.push({
          x: Math.min(x0, x1),
          y: Math.min(y0, y1),
          w: Math.abs(x1 - x0),
          h: Math.abs(y1 - y0),
          fill,
        });
      }
      candidates.push({ name: container.name, glyph: { kind: "fill", fill }, used: false });
    });
    ax.wedges.forEach((wedge, i) => {
      const fill: Fill = { color: COLORS[i % COLORS.length].color, pattern: i % PATTERN_COUNT };
      wedges.push({ d: wedgePath(wedge, sx, sy), fill });
    });
    for (const text of ax.texts) {
      const anchor = text.ha === "left" ? "start" : text.ha === "right" ? "end" : "middle";
      const dy = text.va === "top" ? 0.9 : text.va === "bottom" ? -0.15 : 0.35;
      texts.push({ x: sx(text.x), y: sy(text.y), text: text.text, anchor, dy: dy * 18 * k });
    }
  });

  // Aksene.
  const xTicks = ticksOf(first.xticks, first.xminor, sx);
  const yAxes: ReadableYAxis[] = layout.axes.map((ax, a) => {
    const sy = syOf(a);
    const ticks = ticksOf(ax.yticks, ax.yminor, sy);
    const side: "left" | "right" = ax.yright ? "right" : "left";
    const widest = Math.max(
      0,
      ...ticks.filter((t) => !t.minor).map((t) => pieceWidth(t.label, 18 * k)),
    );
    const own = layout.twin ? axisSeries[a][0] : undefined;
    const gap = 8 * k + widest + 14 * k;
    const titleX = side === "left" ? box.x - gap : box.x + box.w + gap + 10 * k;
    return {
      side,
      ticks,
      title: ax.ylabel,
      titleX,
      ink: own ? own.ink : "var(--py-blekk)",
      glyph: own ? { marker: own.marker, color: own.color } : null,
      offset: ax.yoffset,
    };
  });

  // Større tekst tar mer plass enn matplotlib regnet med; da utvides lerretet utenfor figuren i stedet for
  // å flytte noe.
  const leftNeed = Math.max(
    0,
    ...yAxes
      .filter((a) => a.side === "left")
      .map((a) => 16 * k - (a.title ? a.titleX : box.x - 8 * k - 40 * k)),
  );
  const rightNeed = Math.max(
    0,
    ...yAxes
      .filter((a) => a.side === "right")
      .map((a) => (a.title ? a.titleX : box.x + box.w + 8 * k + 40 * k) + 16 * k - w),
  );
  const xlabelY = Math.max(h - 6 * k, box.y + box.h + 46 * k);
  const view = {
    x: -leftNeed,
    y: 0,
    w: w + leftNeed + rightNeed,
    h: Math.max(h, first.xlabel ? xlabelY + 6 * k : h),
  };

  // Rutenettet.
  const gridParts: string[] = [];
  if (first.xgrid)
    for (const t of xTicks)
      if (!t.minor) gridParts.push(`M${fmt(t.at)} ${fmt(box.y)}v${fmt(box.h)}`);
  layout.axes.forEach((ax, a) => {
    if (ax.ygrid && (a === 0 || !layout.axes[0].ygrid))
      for (const t of yAxes[a].ticks)
        if (!t.minor) gridParts.push(`M${fmt(box.x)} ${fmt(t.at)}h${fmt(box.w)}`);
  });

  const spines = { left: false, right: false, top: false, bottom: false };
  for (const ax of layout.axes)
    for (const side of ["left", "right", "top", "bottom"] as const)
      spines[side] ||= ax.spines[side];

  const legend = buildLegend(layout, candidates, series.length === 0, allPoints, box, k);

  return {
    width: w,
    height: h,
    view,
    xlabelY,
    k,
    box,
    spines,
    grid: gridParts.join(""),
    xTicks,
    xSide: first.xtop ? "top" : "bottom",
    xOffset: first.xoffset,
    yAxes,
    title: layout.axes.find((a) => a.title)?.title ?? null,
    xlabel: first.xlabel,
    series,
    bars,
    wedges,
    texts,
    legend,
  };
}

function baseSeries(i: number, name: string): ReadableSeries {
  const c = COLORS[i % COLORS.length];
  return {
    color: c.color,
    ink: c.ink,
    dash: DASHES[i % DASHES.length],
    marker: MARKERS[i % MARKERS.length],
    paths: [],
    marks: [],
    name,
    scatter: null,
  };
}

function ticksOf(
  major: LayoutTick[],
  minor: LayoutTick[],
  at: (v: number) => number,
): ReadableTick[] {
  const make = (list: LayoutTick[], isMinor: boolean) =>
    list
      .map(([v, text]) => ({ at: at(v), label: pieces(text), minor: isMinor }))
      .filter((t) => Number.isFinite(t.at));
  return [...make(major, false), ...make(minor, true)];
}

/** Banen til en kakebit (eller en ring, når `width` er satt) i figurens piksler. */
function wedgePath(
  wedge: LayoutAxes["wedges"][number],
  sx: (x: number) => number,
  sy: (y: number) => number,
): string {
  const [cx, cy] = wedge.center;
  const point = (r: number, deg: number) => {
    const a = (deg * Math.PI) / 180;
    return `${fmt(sx(cx + r * Math.cos(a)))} ${fmt(sy(cy + r * Math.sin(a)))}`;
  };
  const radii = (r: number) =>
    `${fmt(Math.abs(sx(cx + r) - sx(cx)))} ${fmt(Math.abs(sy(cy + r) - sy(cy)))}`;
  const span = wedge.theta2 - wedge.theta1;
  const outer = wedge.r;
  const inner = wedge.width !== null && wedge.width < wedge.r ? wedge.r - wedge.width : 0;
  const arc = (r: number, from: number, to: number, sweep: 0 | 1) => {
    const full = Math.abs(to - from) >= 359.99;
    if (full)
      return `A${radii(r)} 0 1 ${sweep} ${point(r, (from + to) / 2)}A${radii(r)} 0 1 ${sweep} ${point(r, to)}`;
    return `A${radii(r)} 0 ${Math.abs(to - from) > 180 ? 1 : 0} ${sweep} ${point(r, to)}`;
  };
  // Mot klokka i dataene er sweep 0 på skjermen, der y peker ned.
  let d = `M${point(outer, wedge.theta1)}${arc(outer, wedge.theta1, wedge.theta2, 0)}`;
  if (inner > 0) d += `L${point(inner, wedge.theta2)}${arc(inner, wedge.theta2, wedge.theta1, 1)}Z`;
  else if (Math.abs(span) >= 359.99) d += "Z";
  else d += `L${fmt(sx(cx))} ${fmt(sy(cy))}Z`;
  return d;
}

/** Forklaringen: der matplotlib la den når figuren ikke har kurver eller punktsett; ellers i hjørnet med færrest punkter. */
function buildLegend(
  layout: FigureLayout,
  candidates: { name: string | null; glyph: LegendGlyph; used: boolean }[],
  fromMatplotlib: boolean,
  points: [number, number][],
  box: { x: number; y: number; w: number; h: number },
  k: number,
): ReadableFigure["legend"] {
  const legends = [
    ...layout.axes.map((a) => a.legend).filter((l): l is NonNullable<typeof l> => l !== null),
    ...layout.legends,
  ];
  if (legends.length === 0) return null;
  const labels = [...new Set(legends.flatMap((l) => l.labels))];
  const wedgeFills: Fill[] = layout.axes.flatMap((a) =>
    a.wedges.map((_, i) => ({
      color: COLORS[i % COLORS.length].color,
      pattern: i % PATTERN_COUNT,
    })),
  );
  const entries: { name: string; glyph: LegendGlyph }[] = [];
  if (wedgeFills.length > 0) {
    labels.forEach((name, i) => {
      if (wedgeFills[i]) entries.push({ name, glyph: { kind: "fill", fill: wedgeFills[i] } });
    });
  } else {
    for (const name of labels) {
      const item =
        candidates.find((c) => !c.used && c.name === name) ??
        candidates.find((c) => !c.used && !c.name);
      if (!item) continue;
      item.used = true;
      if (item.glyph.kind === "series") item.glyph.series.name ||= name;
      entries.push({ name, glyph: item.glyph });
    }
  }
  if (entries.length === 0) return null;

  const row = 24 * k;
  const lw = Math.max(...entries.map((e) => textWidth(e.name, 16 * k))) + 66 * k;
  const lh = entries.length * row + 10 * k;
  let at: { x: number; y: number };
  if (fromMatplotlib) {
    // Samme hjørne som matplotlib la forklaringen i: kanten den ligger nærmest figurkanten, står fast.
    const [x0, y0, x1, y1] = legends[0].box;
    const x = (x0 + x1) / 2 < layout.width / 2 ? x0 : x1 - lw;
    const y = (y0 + y1) / 2 < layout.height / 2 ? y0 : y1 - lh;
    at = {
      x: Math.max(2 * k, Math.min(layout.width - lw - 2 * k, x)),
      y: Math.max(2 * k, Math.min(layout.height - lh - 2 * k, y)),
    };
  } else {
    // Hjørnet med færrest punkter, omtrent som `loc="best"`.
    const corners = [
      { x: box.x + 7 * k, y: box.y + 7 * k },
      { x: box.x + box.w - lw - 7 * k, y: box.y + 7 * k },
      { x: box.x + 7 * k, y: box.y + box.h - lh - 7 * k },
      { x: box.x + box.w - lw - 7 * k, y: box.y + box.h - lh - 7 * k },
    ];
    const hits = (c: { x: number; y: number }) =>
      points.reduce(
        (sum, [x, y]) => sum + (x >= c.x && x <= c.x + lw && y >= c.y && y <= c.y + lh ? 1 : 0),
        0,
      );
    at = corners.reduce((a, b) => (hits(b) < hits(a) ? b : a));
  }
  return {
    x: at.x,
    y: at.y,
    w: lw,
    h: lh,
    rows: entries.map((e, i) => ({
      y: at.y + 5 * k + row * i + row / 2,
      name: e.name,
      glyph: e.glyph,
    })),
  };
}
