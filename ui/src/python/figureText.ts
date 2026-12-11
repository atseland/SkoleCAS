// Alt-tekst for plott, laget av beskrivelsen fra matplotlib-backenden (skolepy_mpl.py):
// «Figur 1: Kast med terning. Diagram med 6 søyler. x-aksen («Øyne») går fra 0,5 til 6,5, …»
import { type Key, language, t } from "../i18n";
import type { FigureDescription } from "./runner";

const locale = () => (language() === "en" ? "en-GB" : language() === "nn" ? "nn-NO" : "nb-NO");
const num = (n: number) =>
  new Intl.NumberFormat(locale(), { maximumSignificantDigits: 3 }).format(n);
const list = (items: string[]) =>
  new Intl.ListFormat(locale(), { type: "conjunction" }).format(items);
const quoted = (text: string) => (language() === "en" ? `“${text}”` : `«${text}»`);

const COUNTS: [keyof FigureDescription["axes"][number], Key, Key][] = [
  ["curves", "python.alt.curve", "python.alt.curves"],
  ["points", "python.alt.point", "python.alt.points"],
  ["bars", "python.alt.bar", "python.alt.bars"],
  ["wedges", "python.alt.wedge", "python.alt.wedges"],
  ["guides", "python.alt.guide", "python.alt.guides"],
];

function axesText(ax: FigureDescription["axes"][number]): string {
  const sentences: string[] = [];
  if (ax.title) sentences.push(quoted(ax.title));
  const parts = COUNTS.filter(([field]) => (ax[field] as number) > 0).map(([field, one, many]) => {
    const n = ax[field] as number;
    return n === 1 ? t(one) : t(many, { n });
  });
  sentences.push(
    parts.length ? t("python.alt.with", { parts: list(parts) }) : t("python.alt.empty"),
  );
  if (ax.labels.length)
    sentences.push(t("python.alt.legend", { labels: list(ax.labels.map(quoted)) }));
  if (ax.wedges === 0) {
    const axis = (key: Key, label: string | null, [from, to]: [number, number]) =>
      t(key, { label: label ? ` (${quoted(label)})` : "", from: num(from), to: num(to) });
    sentences.push(
      `${axis("python.alt.xaxis", ax.xlabel, ax.xlim)}, ${axis("python.alt.yaxis", ax.ylabel, ax.ylim)}`,
    );
  }
  return sentences.map((s) => (/[.!?]$/.test(s) ? s : `${s}.`)).join(" ");
}

export function figureText(n: number, description: FigureDescription | null): string {
  const head = t("python.figure", { n });
  if (!description || description.axes.length === 0) return t("python.figureAlt", { n });
  const title = description.title ? ` ${quoted(description.title)}.` : "";
  if (description.axes.length === 1) return `${head}:${title} ${axesText(description.axes[0])}`;
  const parts = description.axes.map(
    (ax, i) =>
      `${t("python.alt.part", { i: i + 1, count: description.axes.length })}: ${axesText(ax)}`,
  );
  return `${head}:${title} ${parts.join(" ")}`;
}
