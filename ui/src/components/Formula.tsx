import katex from "katex";
import { createMemo } from "solid-js";
import { useSpeech } from "../a11y";
import { t, type Key } from "../i18n";
import { appSettings } from "../prefs";

/** `\vec` bruker et kombinerende tegn som nettleserne setter feil over en bokstav. */
const MACROS = { "\\vec": "\\overrightarrow{#1}" };

/** Tegnene et fortegn kan stå rett etter: sammenligninger, piler, «eller/og», åpne parenteser og
    skilletegn. Etter alt annet (`)`, `!`, `⌋` …) er minus et regnetegn. */
const BEFORE_SIGN = new Set([
  "=",
  "≈",
  "≠",
  "<",
  ">",
  "≤",
  "≥",
  "→",
  "⇒",
  "⇔",
  "∨",
  "∧",
  "(",
  "[",
  "{",
  ",",
  ";",
  ":",
]);

/** KaTeX legger fortegnet i `x ≈ -1.4` flatt etter `≈`, og nettleseren setter det da som
    regnetegn med luft på begge sider. Står minus eller pluss rett etter et av tegnene over, er
    det et fortegn og merkes som prefiks. */
const prefixSigns = (mathml: string) =>
  mathml.replace(/(<mo(?: [^>]*)?>([^<]*)<\/mo>)<mo>([−+])<\/mo>/g, (all, prev, op, sign) =>
    BEFORE_SIGN.has(op) ? `${prev}<mo form="prefix">${sign}</mo>` : all,
  );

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
    // Lettlest-modus skriver «eller» der motoren skriver ∨ (løsninger med flere svar).
    const latex = appSettings()?.dyslexia
      ? props.latex.replaceAll("\\lor", `\\text{ ${t("cas.or")} }`)
      : props.latex;
    const out = prefixSigns(
      katex.renderToString(latex, { throwOnError: false, output: "mathml", macros: { ...MACROS } }),
    );
    return label() ? out.replace("<math ", '<math aria-hidden="true" ') : out;
  });
  return (
    <span
      class="math"
      role={label() ? "math" : undefined}
      aria-label={label()}
      innerHTML={html()}
    />
  );
}
