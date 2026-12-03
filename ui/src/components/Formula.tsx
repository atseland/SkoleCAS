import katex from "katex";
import { createMemo } from "solid-js";

export default function Formula(props: { latex: string }) {
  // KaTeX escaper innholdet og tillater ikke rå HTML (trust er av). MathML-delen leses av
  // skjermlesere.
  const html = createMemo(() => katex.renderToString(props.latex, { throwOnError: false }));
  return <span class="math" innerHTML={html()} />;
}
