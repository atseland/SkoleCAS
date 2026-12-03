// LaTeX-tekstene i grafikkvisningen. KaTeX setter dem i vanlig HTML, så de ligger i et lag over
// lerretet; i eksporterte bilder skrives de som vanlig tekst.
import { For } from "solid-js";
import type { DrawItem, DrawList } from "../api";
import { toScreen, type Camera, type Size } from "../render";
import Formula from "./Formula";

type TextItem = Extract<DrawItem, { type: "textBox" }>;

export default function GraphicsTexts(props: { list: DrawList; camera: Camera; size: Size }) {
  const texts = () =>
    props.list.items.filter((i): i is TextItem => i.type === "textBox" && i.latex);
  return (
    <div class="graphics-texts" aria-hidden="true">
      <For each={texts()}>
        {(item) => {
          const at = () => toScreen(props.camera, props.size, item.pos);
          return (
            <span
              data-object={item.object}
              style={{
                left: `${at()[0]}px`,
                top: `${at()[1]}px`,
                color: item.style.color.startsWith("--") ? `var(${item.style.color})` : item.style.color,
                "font-size": `${item.style.pointSize}px`,
              }}
            >
              <Formula latex={item.text} />
            </span>
          );
        }}
      </For>
    </div>
  );
}
