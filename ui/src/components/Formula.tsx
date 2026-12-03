import katex from "katex";
import { createMemo } from "solid-js";
import { useSpeech } from "../a11y";
import { t, type Key } from "../i18n";

export default function Formula(props: {
  latex: string;
  /** Uttrykket som tekst; da får formelen en opplest etikett laget i Rust. */
  text?: string;
  /** Ordet foran formelen, f.eks. «er lik». */
  lead?: Key;
}) {
  // KaTeX escaper innholdet og tillater ikke rå HTML (trust er av). MathML-delen leses av
  // skjermlesere som ikke bruker etiketten.
  const html = createMemo(() => katex.renderToString(props.latex, { throwOnError: false }));
  const said = useSpeech(() => props.text);
  const label = () => {
    const speech = said();
    return speech && (props.lead ? `${t(props.lead)} ${speech}` : speech);
  };
  return (
    <span class="math" role={label() ? "math" : undefined} aria-label={label()} innerHTML={html()} />
  );
}
