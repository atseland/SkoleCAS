// Merket til et objekt i grafikken (strek eller punktmerke), vist ved øyet i CAS-raden, så raden kan
// kobles til figuren uten farge. Merket kommer fra `patternOf` (a11y.ts), samme som tegningen bruker.
import { Show } from "solid-js";
import { type PatternMark } from "../a11y";

export default function PatternBadge(props: { mark: PatternMark; color?: string }) {
  const stroke = () => (props.color?.startsWith("--") ? `var(${props.color})` : "currentColor");
  const dash = () => props.mark.dash?.join(" ");
  return (
    <svg
      class="ik pattern-badge"
      viewBox="0 0 24 24"
      aria-hidden="true"
      data-pattern-dash={dash() ?? "solid"}
      data-pattern-shape={props.mark.shape}
      style={{ color: stroke() }}
    >
      {/* En strek (også heltrukken) er en linje; bare punkter er figurer. */}
      <Show
        when={!props.mark.stroke}
        fallback={
          <path
            d="M2 12H22"
            stroke-dasharray={dash()}
            stroke-width="3"
            fill="none"
            stroke="currentColor"
          />
        }
      >
        <Shape shape={props.mark.shape} />
      </Show>
    </svg>
  );
}

function Shape(props: { shape: PatternMark["shape"] }) {
  return (
    <>
      {props.shape === "dot" && <circle cx="12" cy="12" r="6" fill="currentColor" />}
      {props.shape === "square" && <rect x="6" y="6" width="12" height="12" fill="currentColor" />}
      {props.shape === "diamond" && <path d="M12 4 20 12 12 20 4 12Z" fill="currentColor" />}
      {props.shape === "ring" && (
        <circle cx="12" cy="12" r="6" fill="none" stroke="currentColor" stroke-width="2.5" />
      )}
      {props.shape === "cross" && (
        <path d="M5 5 19 19M19 5 5 19" stroke="currentColor" stroke-width="2.5" />
      )}
    </>
  );
}
