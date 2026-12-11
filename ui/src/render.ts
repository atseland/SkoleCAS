// Tegning av tegnelister på Canvas 2D. All matematikk om innholdet ligger i Rust.
import type { DrawItem, DrawList, Style, Vec2 } from "./api";
import { KNOB_PX, POINT_LABEL_PX, SLIDER_PX } from "./generated/contract";
import { cssColors, fontOf } from "./canvas";

export interface Camera {
  /** Verdenskoordinaten midt i visningen. */
  cx: number;
  cy: number;
  /** Piksler per verdensenhet. */
  scale: number;
  /** Piksler per enhet loddrett delt på vannrett; 1 når den mangler. */
  ratio?: number;
}

const scaleY = (cam: Camera) => cam.scale * (cam.ratio ?? 1);

export interface Size {
  width: number;
  height: number;
}

export function toScreen(cam: Camera, size: Size, [x, y]: Vec2): Vec2 {
  return [size.width / 2 + (x - cam.cx) * cam.scale, size.height / 2 - (y - cam.cy) * scaleY(cam)];
}

export function toWorld(cam: Camera, size: Size, [sx, sy]: Vec2): Vec2 {
  return [
    cam.cx + (sx - size.width / 2) / cam.scale,
    cam.cy - (sy - size.height / 2) / scaleY(cam),
  ];
}

interface Painter {
  ctx: CanvasRenderingContext2D;
  color: (name: string) => string;
  font: string;
  /** Navn og objekttekster står i kursiv STIX (--font-matte), slik grafikk.md ber om. */
  matte: string;
  /** Skriften til tallene på aksene (mono, dempet), slik grafikk.md ber om. */
  mono: string;
  /** Fysiske piksler per CSS-piksel. */
  ratio: number;
  /** Storskjerm: tykkere streker overalt i grafikken. */
  thick: number;
}

function painter(ctx: CanvasRenderingContext2D, ratio: number): Painter {
  const mono = getComputedStyle(ctx.canvas).getPropertyValue("--font-mono").trim();
  const matte = getComputedStyle(ctx.canvas).getPropertyValue("--font-matte").trim();
  const font = fontOf(ctx.canvas);
  const thick = ctx.canvas.ownerDocument.documentElement.hasAttribute("data-storskjerm") ? 1.5 : 1;
  return {
    ctx,
    color: cssColors(ctx.canvas),
    font,
    matte: matte || font,
    mono: mono || "monospace",
    ratio,
    thick,
  };
}

function stroke({ ctx, color, thick }: Painter, style: Style) {
  if (style.width <= 0) return;
  ctx.strokeStyle = color(style.color);
  ctx.lineWidth = style.width * thick;
  ctx.lineJoin = "round";
  ctx.setLineDash(style.dash ?? []);
  ctx.stroke();
}

function fill({ ctx, color }: Painter, style: Style) {
  if (style.fillOpacity <= 0) return;
  ctx.save();
  ctx.globalAlpha = style.fillOpacity;
  ctx.fillStyle = color(style.color);
  ctx.fill();
  ctx.restore();
}

/** Legg loddrette og vannrette linjer midt i en fysisk piksel, så de blir skarpe. */
function crisp(points: Vec2[], width: number, ratio: number): Vec2[] {
  if (points.length !== 2) return points;
  const odd = Math.round(width * ratio) % 2 === 1;
  const snap = (v: number) => (Math.round(v * ratio - (odd ? 0.5 : 0)) + (odd ? 0.5 : 0)) / ratio;
  const [[x1, y1], [x2, y2]] = points;
  if (x1 === x2)
    return [
      [snap(x1), y1],
      [snap(x2), y2],
    ];
  if (y1 === y2)
    return [
      [x1, snap(y1)],
      [x2, snap(y2)],
    ];
  return points;
}

function path(ctx: CanvasRenderingContext2D, points: Vec2[]) {
  ctx.beginPath();
  points.forEach(([x, y], i) => (i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y)));
}

function text(
  p: Painter,
  color: string,
  size: number,
  shown: string,
  [x, y]: Vec2,
  italic = false,
) {
  // Tallene på aksene får et ekte minustegn (U+2212) i stedet for bindestrek.
  const content = color === "--axis-label" ? shown.replace(/^-(?=\d)/, "\u2212") : shown;
  // Tallene på aksene har egen farge (--axis-label) og står i mono; navn og tekster i vanlig skrift.
  p.ctx.font = italic
    ? `italic ${size}px ${p.matte}`
    : `${size}px ${color === "--axis-label" ? p.mono : p.font}`;
  p.ctx.setLineDash([]);
  if (italic) {
    // Liten flate-lapp bak navnet, så det leses mot kurver og rutenett.
    const { width } = p.ctx.measureText(content);
    p.ctx.fillStyle = p.color("--surface");
    p.ctx.globalAlpha *= 0.9;
    p.ctx.beginPath();
    p.ctx.roundRect(x - 3, y - size * 0.8, width + 6, size * 1.1, 4);
    p.ctx.fill();
    p.ctx.globalAlpha /= 0.9;
  }
  p.ctx.lineWidth = 3;
  p.ctx.strokeStyle = p.color("--surface");
  p.ctx.strokeText(content, x, y);
  p.ctx.fillStyle = p.color(color);
  p.ctx.fillText(content, x, y);
}

/** Bred, svak strek bak et uthevet objekt. */
function halo(p: Painter, style: Style) {
  p.ctx.save();
  p.ctx.globalAlpha = 0.25;
  stroke(p, { ...style, width: style.width + 7, dash: null });
  p.ctx.restore();
}

export { SLIDER_PX };

export function sliderGeometry(
  item: { pos: Vec2; value: number; min: number; max: number },
  cam: Camera,
  size: Size,
) {
  const [x, y] = toScreen(cam, size, item.pos);
  const share = item.max > item.min ? (item.value - item.min) / (item.max - item.min) : 0;
  return { x, y, knob: x + Math.min(1, Math.max(0, share)) * SLIDER_PX };
}

function marker(p: Painter, shape: string, style: Style, [x, y]: Vec2, r: number) {
  const { ctx, color } = p;
  ctx.beginPath();
  if (shape === "cross") {
    ctx.moveTo(x - r, y - r);
    ctx.lineTo(x + r, y + r);
    ctx.moveTo(x - r, y + r);
    ctx.lineTo(x + r, y - r);
    stroke(p, { ...style, width: 2, dash: null });
    return;
  }
  if (shape === "square") ctx.rect(x - r, y - r, 2 * r, 2 * r);
  else if (shape === "diamond") {
    ctx.moveTo(x, y - 1.3 * r);
    ctx.lineTo(x + 1.3 * r, y);
    ctx.lineTo(x, y + 1.3 * r);
    ctx.lineTo(x - 1.3 * r, y);
    ctx.closePath();
  } else ctx.arc(x, y, r, 0, 2 * Math.PI);
  if (shape === "ring") {
    ctx.fillStyle = color("--surface");
    ctx.fill();
    stroke(p, { ...style, width: 2, dash: null });
  } else {
    ctx.fillStyle = color(style.color);
    ctx.fill();
  }
}

export function render(
  ctx: CanvasRenderingContext2D,
  lists: DrawList[],
  cam: Camera,
  size: Size,
  ratio: number,
  highlight: ReadonlySet<number>,
) {
  ctx.clearRect(0, 0, size.width, size.height);
  const p = painter(ctx, ratio);
  const screen = (point: Vec2) => toScreen(cam, size, point);
  const marked = (id: number | null) => id !== null && highlight.has(id);
  const draw = (item: DrawItem) => {
    switch (item.type) {
      case "dots": {
        ctx.save();
        ctx.globalAlpha *= 0.45;
        ctx.fillStyle = p.color(item.style.color);
        ctx.beginPath();
        const radius = item.style.pointSize * 0.6;
        for (const point of item.points) {
          const [x, y] = screen(point);
          ctx.moveTo(x + radius, y);
          ctx.arc(x, y, radius, 0, 2 * Math.PI);
        }
        ctx.fill();
        ctx.restore();
        break;
      }
      case "ghost":
        ctx.save();
        ctx.globalAlpha *= 0.4;
        item.items.forEach(draw);
        ctx.restore();
        break;
      case "polyline":
        path(ctx, crisp(item.points.map(screen), item.style.width, p.ratio));
        if (marked(item.object)) halo(p, item.style);
        stroke(p, item.style);
        break;
      case "polygon":
        path(ctx, item.points.map(screen));
        ctx.closePath();
        fill(p, item.style);
        if (marked(item.object)) halo(p, item.style);
        stroke(p, item.style);
        break;
      case "circle": {
        const [x, y] = screen(item.center);
        ctx.beginPath();
        const radius = Math.abs(item.radius);
        ctx.ellipse(x, y, radius * cam.scale, radius * scaleY(cam), 0, 0, 2 * Math.PI);
        fill(p, item.style);
        if (marked(item.object)) halo(p, item.style);
        stroke(p, item.style);
        break;
      }
      case "point": {
        const [x, y] = screen(item.pos);
        const radius = item.style.pointSize / 2;
        if (marked(item.object)) {
          ctx.beginPath();
          ctx.arc(x, y, radius * 2.2, 0, 2 * Math.PI);
          fill(p, { ...item.style, fillOpacity: 0.22 });
        }
        ctx.beginPath();
        ctx.arc(x, y, radius, 0, 2 * Math.PI);
        ctx.fillStyle = p.color(item.style.color);
        ctx.fill();
        // Fylt prikk med flate-kant, slik at den skiller seg fra streker under.
        ctx.lineWidth = 2;
        ctx.setLineDash([]);
        ctx.strokeStyle = p.color("--surface");
        ctx.stroke();
        if (item.label !== null) {
          // Punktstørrelsen er diameteren, så etiketten får fast skriftstørrelse.
          text(
            p,
            item.style.color,
            POINT_LABEL_PX,
            item.label,
            [x + radius + 3, y - radius - 3],
            true,
          );
        }
        break;
      }
      case "text":
        // Aksenavnene er bokser i HTML-laget over lerretet (AxisNames).
        if (item.axis) break;
        text(
          p,
          item.style.color,
          item.style.pointSize,
          item.text,
          screen(item.pos),
          item.style.color !== "--axis-label",
        );
        break;
      case "background":
        ctx.fillStyle = p.color(item.color);
        ctx.fillRect(0, 0, size.width, size.height);
        break;
      case "region":
        ctx.beginPath();
        for (const ring of item.rings) {
          ring.map(screen).forEach(([x, y], i) => (i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y)));
          ctx.closePath();
        }
        fill(p, item.style);
        if (marked(item.object)) fill(p, { ...item.style, fillOpacity: 0.12 });
        break;
      case "marker": {
        const [x, y] = screen(item.pos);
        const radius = item.style.pointSize / 2;
        if (marked(item.object)) {
          ctx.beginPath();
          ctx.arc(x, y, radius * 2.2, 0, 2 * Math.PI);
          fill(p, { ...item.style, fillOpacity: 0.22 });
        }
        marker(p, item.shape, item.style, [x, y], radius);
        if (item.label !== null) {
          text(
            p,
            item.style.color,
            POINT_LABEL_PX,
            item.label,
            [x + radius + 3, y - radius - 3],
            true,
          );
        }
        break;
      }
      case "textBox":
        // LaTeX settes som MathML i et lag over lerretet.
        if (!item.latex) {
          text(p, item.style.color, item.style.pointSize, item.text, screen(item.pos));
        }
        break;
      case "slider": {
        const { x, y, knob } = sliderGeometry(item, cam, size);
        ctx.save();
        ctx.lineCap = "round";
        ctx.beginPath();
        ctx.moveTo(x, y);
        ctx.lineTo(x + SLIDER_PX, y);
        stroke(p, { ...item.style, width: 3, dash: null });
        ctx.restore();
        ctx.beginPath();
        ctx.arc(knob, y, marked(item.object) ? KNOB_PX + 2 : KNOB_PX, 0, 2 * Math.PI);
        ctx.fillStyle = p.color(item.style.color);
        ctx.fill();
        text(p, item.style.color, POINT_LABEL_PX, item.text, [x, y - 12], true);
        break;
      }
    }
  };
  for (const list of lists) list.items.forEach(draw);
}
