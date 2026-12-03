// Bilde av 3D-visningen: scenen hentes fra motoren og tegnes på nytt i et eget lerret, så det
// virker også når 3D-panelet ikke er fremme. WebGL-bildet leses i samme omgang som det tegnes, og
// tekstene, som i visningen er vanlige elementer over lerretet, skrives oppå.
import { OBJECT_PALETTE } from "../generated/contract";
import { prefsApi } from "../prefsApi";
import { spaceApi } from "../spaceApi";
import "../styles/space.css";
import { viewBox } from "./camera";
import { orbit, spaceSize } from "./orbit";

/** Størrelsen når 3D-visningen ikke har vært vist. */
const FALLBACK = { width: 900, height: 600 };
/** Største side på bildet, i piksler. */
const LARGEST = 8192;

/** Hvit bakgrunn og det lyse temaets farger, uansett hvilket tema appen bruker. */
function lightColors(): (name: string) => string {
  const root = document.documentElement;
  const chosen = root.dataset.theme;
  const probe = document.createElement("div");
  probe.className = "space";
  probe.hidden = true;
  root.dataset.theme = "light";
  document.body.append(probe);
  const css = getComputedStyle(probe);
  const known = new Map<string, string>();
  // Alle fargene leses mens temaet er byttet; ingenting rekker å bli tegnet imens.
  const names = ["--grid", "--focus", "--ink", "--axis-x", "--axis-y", "--axis-z", "--geo-ink", "--geo-dependent", ...OBJECT_PALETTE];
  for (const name of names) known.set(name, css.getPropertyValue(name).trim());
  probe.remove();
  if (chosen === undefined) delete root.dataset.theme;
  else root.dataset.theme = chosen;
  return (name) => (name.startsWith("--") ? known.get(name) || "#1b2430" : name);
}

export async function snapshot3d(scale: number, transparent: boolean): Promise<HTMLCanvasElement> {
  const shown = spaceSize();
  const size = shown && shown.width >= 1 && shown.height >= 1 ? shown : FALLBACK;
  const ratio = Math.min(scale, LARGEST / size.width, LARGEST / size.height);
  const camera = orbit();
  const [{ SpaceRenderer }, scene] = await Promise.all([
    import("./renderer"),
    spaceApi.scene(viewBox(camera), "fine"),
  ]);
  const color = lightColors();
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(size.width * ratio);
  canvas.height = Math.round(size.height * ratio);
  const paint = canvas.getContext("2d")!;
  if (!transparent) {
    paint.fillStyle = "#ffffff";
    paint.fillRect(0, 0, canvas.width, canvas.height);
  }
  const renderer = new SpaceRenderer(document.createElement("canvas"));
  try {
    renderer.resize(size.width, size.height, ratio);
    renderer.setContent(scene, color);
    renderer.render(camera);
    paint.drawImage(renderer.canvas, 0, 0, canvas.width, canvas.height);
    paint.scale(ratio, ratio);
    paint.textBaseline = "top";
    const family = getComputedStyle(document.body).fontFamily;
    const write = (text: string, pos: [number, number, number], tint: string, point: boolean) => {
      const at = renderer.project(pos);
      if (!at.visible || !text) return;
      paint.font = `${point ? "600 14px" : "12px"} ${family}`;
      paint.fillStyle = color(tint);
      // Samme forskyvning som i visningen, se styles/space.css.
      paint.fillText(text, at.x + (point ? 7 : 3), at.y - (point ? 19 : 7));
    };
    for (const label of renderer.labels) write(label.text, label.pos, label.style.color, false);
    for (const p of renderer.points) write(p.label ?? "", p.pos, p.style.color, true);
  } finally {
    renderer.dispose();
  }
  return canvas;
}

const toBlob = (canvas: HTMLCanvasElement) =>
  new Promise<Blob>((done, failed) =>
    canvas.toBlob((b) => (b ? done(b) : failed(new Error("toBlob"))), "image/png"),
  );

export async function save3dPng(scale: number, transparent: boolean) {
  const canvas = await snapshot3d(scale, transparent);
  return prefsApi.savePng(canvas.toDataURL("image/png").split(",")[1]);
}

export async function copy3dImage(scale: number, transparent: boolean) {
  const blob = snapshot3d(scale, transparent).then(toBlob);
  // Løftet gis videre uten å vente, slik WebKit krever.
  await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
}
