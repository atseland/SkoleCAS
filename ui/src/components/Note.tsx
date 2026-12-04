// Beskjeden motoren legger ved et svar. Uttrykk i den settes som formler, slik svarene settes.
import { For } from "solid-js";
import { errorParts, type MathPart } from "../i18n";
import type { EngineError } from "../generated/dto";
import Formula from "./Formula";

const formula = (part: string | MathPart) =>
  typeof part === "string" ? part : <Formula latex={part.latex} text={part.text} />;

export default function Note(props: { note: EngineError; class?: string }) {
  return (
    <p class={props.class}>
      <For each={errorParts(props.note)}>{formula}</For>
    </p>
  );
}
