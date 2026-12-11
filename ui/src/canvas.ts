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

/** Skjermens fysiske piksler per CSS-piksel. */
export const pixelRatio = () => window.devicePixelRatio || 1;

/** Skriften på `element`, slik lerretet skal skrive den. */
export const fontOf = (element: Element) => getComputedStyle(element).fontFamily;

/** 2D-konteksten. Nettleseren gir den for et lerret som ikke har en annen kontekst; ellers er det
 * en programfeil. */
export function context2d(canvas: HTMLCanvasElement): CanvasRenderingContext2D {
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Lerretet har ingen 2D-kontekst");
  return ctx;
}

/** Størrelsen et bilde får av en visning som ikke har vært vist. */
export const UNSHOWN = { width: 900, height: 600 };

/**
 * Gi lerretet `width` × `height` CSS-piksler i skjermens oppløsning, og en kontekst som tegner i
 * CSS-piksler. Lerretet tømmes, unntatt når `keep` ber om å beholde det og størrelsen er uendret.
 */
export function fitCanvas(canvas: HTMLCanvasElement, width: number, height: number, keep = false) {
  const ratio = pixelRatio();
  const wide = Math.round(width * ratio);
  const high = Math.round(height * ratio);
  if (!keep || canvas.width !== wide) canvas.width = wide;
  if (!keep || canvas.height !== high) canvas.height = high;
  const ctx = canvas.getContext("2d");
  ctx?.setTransform(ratio, 0, 0, ratio, 0, 0);
  return { ctx, ratio };
}

/** SVG-teksten som adresse et bilde kan lastes fra. */
export const svgUrl = (svg: string) =>
  `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;

/** Lerretet som adressen til en PNG-fil. */
export const pngUrl = (canvas: HTMLCanvasElement) => canvas.toDataURL("image/png");

/** PNG-filen som base64, slik motoren tar imot den. */
export const pngData = (canvas: HTMLCanvasElement) => pngUrl(canvas).split(",")[1];

const pngBlob = (canvas: HTMLCanvasElement) =>
  new Promise<Blob>((done, failed) =>
    canvas.toBlob((blob) => (blob ? done(blob) : failed(new Error("toBlob"))), "image/png"),
  );

/** Legg bildet på utklippstavlen. Løftet gis videre uten å vente, slik WebKit krever. */
export const copyPng = (canvas: Promise<HTMLCanvasElement>) =>
  navigator.clipboard.write([new ClipboardItem({ "image/png": canvas.then(pngBlob) })]);
