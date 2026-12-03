// Bilder av grafikkvisningen. SVG lages i Rust; PNG er den samme filen tegnet i ønsket
// oppløsning, så de to blir like.
import type { ViewId } from "./api";
import { ratioOf } from "./prefs";
import { prefsApi, type ImageRequest } from "./prefsApi";
import { cameras, sizes, viewportOf } from "./viewstate";
import { copyPng, pngData } from "./canvas";

const FALLBACK = { width: 900, height: 600 };

export function imageRequest(view: ViewId, scale: number, transparent: boolean): ImageRequest {
  const shown = sizes[view][0]();
  const size = shown && shown.width >= 1 && shown.height >= 1 ? shown : FALLBACK;
  const viewport = viewportOf({ ...cameras[view][0](), ratio: ratioOf(view) }, size);
  return { view, viewport, scale, transparent };
}

async function draw(request: ImageRequest): Promise<HTMLCanvasElement> {
  const svg = await prefsApi.renderSvg(request);
  const image = new Image();
  image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(request.viewport.widthPx * request.scale);
  canvas.height = Math.round(request.viewport.heightPx * request.scale);
  canvas.getContext("2d")!.drawImage(image, 0, 0, canvas.width, canvas.height);
  return canvas;
}

export async function savePng(request: ImageRequest) {
  const canvas = await draw(request);
  return prefsApi.savePng(pngData(canvas));
}

export const copyImage = (request: ImageRequest) => copyPng(draw(request));
