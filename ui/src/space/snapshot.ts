// Bilde av 3D-visningen: scenen hentes fra motoren og tegnes på nytt i et eget lerret, så det
// virker også når 3D-panelet ikke er fremme. WebGL-bildet leses i samme omgang som det tegnes, og
// tekstene, som i visningen er vanlige elementer over lerretet, skrives oppå.
import { prefsApi } from "../prefsApi";
import { spaceApi } from "../spaceApi";
import "../styles/space.css";
import { viewBox } from "./camera";
import { orbit, spaceSize } from "./orbit";
import { context2d, copyPng, cssColors, fontOf, pngData, UNSHOWN } from "../canvas";
import { MARKS, markOf, type Mark } from "./marks";

/** Største side på bildet, i piksler. */
const LARGEST = 8192;

/**
 * Utfør `draw` med det lyse temaets farger, uansett hvilket tema appen bruker. `draw` må gjøre alt
 * i ett strekk: da rekker ingenting å bli vist i feil tema.
 */
function inLightTheme(draw: (color: (name: string) => string) => void) {
  const root = document.documentElement;
  const chosen = root.dataset.theme;
  const probe = document.createElement("div");
  probe.className = "space";
  probe.hidden = true;
  root.dataset.theme = "light";
  document.body.append(probe);
  try {
    draw(cssColors(probe));
  } finally {
    probe.remove();
    if (chosen === undefined) delete root.dataset.theme;
    else root.dataset.theme = chosen;
  }
}

export async function snapshot3d(scale: number, transparent: boolean): Promise<HTMLCanvasElement> {
  const shown = spaceSize();
  const size = shown && shown.width >= 1 && shown.height >= 1 ? shown : UNSHOWN;
  const ratio = Math.min(scale, LARGEST / size.width, LARGEST / size.height);
  const camera = orbit();
  const [{ SpaceRenderer }, scene] = await Promise.all([
    import("./renderer"),
    spaceApi.scene(viewBox(camera), "fine"),
  ]);
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(size.width * ratio);
  canvas.height = Math.round(size.height * ratio);
  const paint = context2d(canvas);
  const renderer = new SpaceRenderer(document.createElement("canvas"));
  try {
    inLightTheme((color) => {
      if (!transparent) {
        paint.fillStyle = color("--surface");
        paint.fillRect(0, 0, canvas.width, canvas.height);
      }
      renderer.resize(size.width, size.height, ratio);
      renderer.setContent(scene, color);
      renderer.render(camera);
      paint.drawImage(renderer.canvas, 0, 0, canvas.width, canvas.height);
      paint.scale(ratio, ratio);
      paint.textBaseline = "top";
      const style = getComputedStyle(document.body);
      const families = {
        body: fontOf(document.body),
        mono: style.getPropertyValue("--font-mono").trim() || "monospace",
        matte: style.getPropertyValue("--font-matte").trim() || fontOf(document.body),
      };
      const write = (text: string, pos: [number, number, number], tint: string, mark: Mark) => {
        const at = renderer.project(pos);
        if (!at.visible || !text) return;
        paint.font = `${mark.italic ? "italic " : ""}${mark.weight} ${mark.size}px ${families[mark.face]}`;
        // Lappen bak teksten i designet er flate-farget; i bildet er det en glorie.
        paint.lineWidth = 4;
        paint.lineJoin = "round";
        paint.strokeStyle = color("--surface");
        paint.strokeText(text, at.x + mark.dx, at.y + mark.dy + 1);
        paint.fillStyle = color(tint);
        // Linjen på skjermen har en piksel luft over bokstavene.
        paint.fillText(text, at.x + mark.dx, at.y + mark.dy + 1);
      };
      for (const label of renderer.labels)
        write(label.text, label.pos, label.style.color, markOf(label.style.color));
      for (const p of renderer.points) write(p.label ?? "", p.pos, p.style.color, MARKS.point);
    });
  } finally {
    renderer.dispose();
  }
  return canvas;
}

export async function save3dPng(scale: number, transparent: boolean) {
  const canvas = await snapshot3d(scale, transparent);
  return prefsApi.savePng(pngData(canvas));
}

export const copy3dImage = (scale: number, transparent: boolean) =>
  copyPng(snapshot3d(scale, transparent));
