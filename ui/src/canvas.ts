// Felles for lerretene: farger fra CSS-variabler, skjermens oppløsning og lerret som bilde.

/** Slår opp fargenavn slik de er på `element`: en CSS-variabel (`--grid`) leses derfra, alt annet
 * er selve fargen. Oppslagene huskes, så lag en ny for hver tegning. */
export function cssColors(element: Element): (name: string) => string {
  const css = getComputedStyle(element);
  const known = new Map<string, string>();
  return (name) => {
    if (!name.startsWith("--")) return name;
    let value = known.get(name);
    if (value === undefined) {
      value = css.getPropertyValue(name).trim() || css.color;
      known.set(name, value);
    }
    return value;
  };
}

/**
 * Gi lerretet `width` × `height` CSS-piksler i skjermens oppløsning, og en kontekst som tegner i
 * CSS-piksler. Lerretet tømmes, unntatt når `keep` ber om å beholde det og størrelsen er uendret.
 */
export function fitCanvas(canvas: HTMLCanvasElement, width: number, height: number, keep = false) {
  const ratio = window.devicePixelRatio || 1;
  const wide = Math.round(width * ratio);
  const high = Math.round(height * ratio);
  if (!keep || canvas.width !== wide) canvas.width = wide;
  if (!keep || canvas.height !== high) canvas.height = high;
  const ctx = canvas.getContext("2d");
  ctx?.setTransform(ratio, 0, 0, ratio, 0, 0);
  return { ctx, ratio };
}

/** PNG-filen som base64, slik motoren tar imot den. */
export const pngData = (canvas: HTMLCanvasElement) => canvas.toDataURL("image/png").split(",")[1];

const pngBlob = (canvas: HTMLCanvasElement) =>
  new Promise<Blob>((done, failed) =>
    canvas.toBlob((blob) => (blob ? done(blob) : failed(new Error("toBlob"))), "image/png"),
  );

/** Legg bildet på utklippstavlen. Løftet gis videre uten å vente, slik WebKit krever. */
export const copyPng = (canvas: Promise<HTMLCanvasElement>) =>
  navigator.clipboard.write([new ClipboardItem({ "image/png": canvas.then(pngBlob) })]);
