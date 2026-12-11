// Leser en PDF i node (pdfjs-dist), så samme sjekk virker på macOS og i Windows-VM-en.
import { readFileSync } from "node:fs";
import { getDocument, OPS } from "pdfjs-dist/legacy/build/pdf.mjs";

/** A4 i punkter (1/72 tomme). */
export const A4 = { width: 595.28, height: 841.89 };

/** Operasjoner som tegner et bilde (rasterbilde eller innebygd bilde). */
const IMAGE_OPS = new Set(
  [
    OPS.paintImageXObject,
    OPS.paintInlineImageXObject,
    OPS.paintImageMaskXObject,
    OPS.paintImageXObjectRepeat,
  ].filter((op) => op !== undefined),
);

/**
 * `{ pages: [{ width, height, text, items, images }] }` for PDF-filen på `file`. `items` er
 * tekstbitene hver for seg (en aksetekst i en figur er sin egen bit).
 */
export async function readPdf(file) {
  const data = new Uint8Array(readFileSync(file));
  const task = getDocument({ data, useSystemFonts: false, isEvalSupported: false });
  const pdf = await task.promise;
  try {
    const pages = [];
    for (let n = 1; n <= pdf.numPages; n++) {
      const page = await pdf.getPage(n);
      const { width, height } = page.getViewport({ scale: 1 });
      const items = (await page.getTextContent()).items
        .filter((item) => "str" in item)
        .map((item) => item.str);
      const text = items.join(" ");
      const ops = await page.getOperatorList();
      const images = ops.fnArray.filter((op) => IMAGE_OPS.has(op)).length;
      pages.push({ width, height, text, items, images });
    }
    return { pages };
  } finally {
    await task.destroy();
  }
}

/** Er siden A4 (stående), innenfor ett punkt? */
export const isA4 = (page) =>
  Math.abs(page.width - A4.width) < 1 && Math.abs(page.height - A4.height) < 1;
