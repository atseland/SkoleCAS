// Fargemerket foran et objekt i Utforsk: viser det som tegnes i grafikken, en strek med samme
// strektype og farge, et punkt eller en ring for en glider. Fargen er aldri det eneste som skiller
// to objekter: mønstrene (strek og punktform) følger de samme valgene som lerretet.
import { Match, Switch } from "solid-js";
import { patternOf } from "../a11y";
import type { ObjectDto, ObjectKind } from "../api";
import { cssColor } from "../color";

const POINTS: ObjectKind[] = ["point", "point3"];
/** Objekter uten tegning på egen strek: tall, tekst, lister og matriser. */
const PLAIN: ObjectKind[] = ["number", "text", "list", "matrix", "angle"];

export type MarkKind = "line" | "point" | "ring" | "plain";

export const markKind = (object: ObjectDto): MarkKind =>
  object.slider ? "ring" : POINTS.includes(object.kind) ? "point" : PLAIN.includes(object.kind) ? "plain" : "line";

export default function Merke(props: { object: ObjectDto }) {
  const color = () => cssColor(props.object.color);
  const pattern = () => patternOf(props.object.color);
  // Strekmønsteret er målt for lerretet; merket er en tredel kortere.
  const dash = () => pattern().dash?.map((n) => Math.max(1.5, Math.round(n * 0.7 * 10) / 10)).join(" ");
  return (
    <svg viewBox="0 0 28 20" aria-hidden="true" data-mark={markKind(props.object)}>
      <Switch>
        <Match when={markKind(props.object) === "line"}>
          <path class="g-kurve" d="M2 10h24" style={{ stroke: color() }} stroke-dasharray={dash()} />
        </Match>
        <Match when={markKind(props.object) === "ring"}>
          <circle cx="14" cy="10" r="6" class="fyll-flate" style={{ stroke: color() }} stroke-width="2.5" />
        </Match>
        <Match when={true}>
          <Shape shape={pattern().shape} color={color()} />
        </Match>
      </Switch>
    </svg>
  );
}

function Shape(props: { shape: string; color: string }) {
  return (
    <Switch>
      <Match when={props.shape === "square"}>
        <rect x="8" y="4" width="12" height="12" style={{ fill: props.color }} />
      </Match>
      <Match when={props.shape === "diamond"}>
        <path d="M14 2l8 8-8 8-8-8z" style={{ fill: props.color }} />
      </Match>
      <Match when={props.shape === "ring"}>
        <circle cx="14" cy="10" r="6" class="fyll-flate" style={{ stroke: props.color }} stroke-width="2.5" />
      </Match>
      <Match when={props.shape === "cross"}>
        <path d="M8 4l12 12M20 4L8 16" fill="none" stroke-width="2.5" style={{ stroke: props.color }} />
      </Match>
      <Match when={true}>
        <circle cx="14" cy="10" r="6" style={{ fill: props.color }} />
      </Match>
    </Switch>
  );
}
