// Tegning av tegnelister på Canvas 2D. All matematikk om innholdet ligger i Rust.
import type { DrawList, Style, Vec2 } from "./api";

export interface Camera {
  /** Verdenskoordinaten midt i visningen. */
  cx: number;
  cy: number;
  /** Piksler per verdensenhet. */
  scale: number;
}

export interface Size {
  width: number;
  height: number;
}

export function toScreen(cam: Camera, size: Size, [x, y]: Vec2): Vec2 {
  return [size.width / 2 + (x - cam.cx) * cam.scale, size.height / 2 - (y - cam.cy) * cam.scale];
}

export function toWorld(cam: Camera, size: Size, [sx, sy]: Vec2): Vec2 {
  return [cam.cx + (sx - size.width / 2) / cam.scale, cam.cy - (sy - size.height / 2) / cam.scale];
}

interface Painter {
  ctx: CanvasRenderingContext2D;
  color: (name: string) => string;
  font: string;
  /** Fysiske piksler per CSS-piksel. */
  ratio: number;
}

function painter(ctx: CanvasRenderingContext2D, ratio: number): Painter {
  const css = getComputedStyle(ctx.canvas);
  const cache = new Map<string, string>();
  const color = (name: string) => {
    if (!name.startsWith("--")) return name;
    let value = cache.get(name);
    if (value === undefined) {
      value = css.getPropertyValue(name).trim() || css.color;
      cache.set(name, value);
    }
    return value;
  };
  return { ctx, color, font: css.fontFamily, ratio };
}

function stroke({ ctx, color }: Painter, style: Style) {
  if (style.width <= 0) return;
  ctx.strokeStyle = color(style.color);
  ctx.lineWidth = style.width;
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
  if (x1 === x2) return [[snap(x1), y1], [snap(x2), y2]];
  if (y1 === y2) return [[x1, snap(y1)], [x2, snap(y2)]];
  return points;
}

function path(ctx: CanvasRenderingContext2D, points: Vec2[]) {
  ctx.beginPath();
  points.forEach(([x, y], i) => (i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y)));
}

function text(p: Painter, color: string, size: number, content: string, [x, y]: Vec2) {
  p.ctx.font = `${size}px ${p.font}`;
  p.ctx.lineWidth = 3;
  p.ctx.setLineDash([]);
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
  for (const item of lists.flatMap((list) => list.items)) {
    switch (item.type) {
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
        ctx.arc(x, y, Math.abs(item.radius) * cam.scale, 0, 2 * Math.PI);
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
        if (item.label !== null) {
          // Punktstørrelsen er diameteren, så etiketten får fast skriftstørrelse.
          text(p, item.style.color, 14, item.label, [x + radius + 3, y - radius - 3]);
        }
        break;
      }
      case "text":
        text(p, item.style.color, item.style.pointSize, item.text, screen(item.pos));
        break;
    }
  }
}
