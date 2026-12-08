import katex from "katex";
import { createMemo } from "solid-js";
import { useSpeech } from "../a11y";
import { t, type Key } from "../i18n";

/** `\vec` bruker et kombinerende tegn som nettleserne setter feil over en bokstav. */
const MACROS = { "\\vec": "\\overrightarrow{#1}" };

export default function Formula(props: {
  latex: string;
  /** Uttrykket som tekst; da får formelen en opplest etikett laget i Rust. */
  text?: string;
  /** Ordet foran formelen, f.eks. «er lik». */
  lead?: Key;
}) {
  const said = useSpeech(() => props.text);
  const label = () => {
    const speech = said();
    return speech && (props.lead ? `${t(props.lead)} ${speech}` : speech);
  };
  // KaTeX escaper innholdet og tillater ikke rå HTML (trust er av). Utdata er ren MathML som
  // nettleseren setter. Finnes en opplest etikett, bærer det ytre elementet den, og MathML-en
  // skjules for hjelpemidler så formelen ikke leses to ganger. Uten etikett leses MathML-en direkte.
  const html = createMemo(() => {
    const out = katex.renderToString(props.latex, { throwOnError: false, output: "mathml", macros: { ...MACROS } });
    return label() ? out.replace("<math ", '<math aria-hidden="true" ') : out;
  });
  return (
    <span class="math" role={label() ? "math" : undefined} aria-label={label()} innerHTML={html()} />
  );
}
