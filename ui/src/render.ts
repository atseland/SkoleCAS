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

function stroke(ctx: CanvasRenderingContext2D, style: Style) {
  if (style.width <= 0) return;
  ctx.strokeStyle = style.color;
  ctx.lineWidth = style.width;
  ctx.setLineDash(style.dash ?? []);
  ctx.stroke();
}

function fill(ctx: CanvasRenderingContext2D, style: Style) {
  if (style.fillOpacity <= 0) return;
  ctx.save();
  ctx.globalAlpha = style.fillOpacity;
  ctx.fillStyle = style.color;
  ctx.fill();
  ctx.restore();
}

function path(ctx: CanvasRenderingContext2D, points: Vec2[]) {
  ctx.beginPath();
  points.forEach(([x, y], i) => (i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y)));
}

function label(ctx: CanvasRenderingContext2D, style: Style, text: string, [x, y]: Vec2) {
  ctx.fillStyle = style.color;
  ctx.font = `${style.pointSize}px system-ui, sans-serif`;
  ctx.fillText(text, x, y);
}

export function render(ctx: CanvasRenderingContext2D, list: DrawList, cam: Camera, size: Size) {
  ctx.clearRect(0, 0, size.width, size.height);
  const screen = (p: Vec2) => toScreen(cam, size, p);
  for (const item of list.items) {
    switch (item.type) {
      case "polyline":
        path(ctx, item.points.map(screen));
        stroke(ctx, item.style);
        break;
      case "polygon":
        path(ctx, item.points.map(screen));
        ctx.closePath();
        fill(ctx, item.style);
        stroke(ctx, item.style);
        break;
      case "circle": {
        const [x, y] = screen(item.center);
        ctx.beginPath();
        ctx.arc(x, y, Math.abs(item.radius) * cam.scale, 0, 2 * Math.PI);
        fill(ctx, item.style);
        stroke(ctx, item.style);
        break;
      }
      case "point": {
        const [x, y] = screen(item.pos);
        const radius = item.style.pointSize / 2;
        ctx.beginPath();
        ctx.arc(x, y, radius, 0, 2 * Math.PI);
        ctx.fillStyle = item.style.color;
        ctx.fill();
        if (item.label !== null) {
          // Punktstørrelsen er diameteren, så etiketten får fast skriftstørrelse.
          label(ctx, { ...item.style, pointSize: 14 }, item.label, [x + radius + 3, y - radius - 3]);
        }
        break;
      }
      case "text":
        label(ctx, item.style, item.text, screen(item.pos));
        break;
    }
  }
}
