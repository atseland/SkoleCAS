// Tekstene og punktmerkene ligger som vanlige elementer over lerretet.
import type { Vec3 } from "../spaceApi";
import { MARKS } from "./marks";
import type { LabelItem, PointItem, SpaceRenderer } from "./renderer";

interface Placed {
  element: HTMLElement;
  pos: Vec3;
}

export function spaceOverlay(host: () => HTMLElement, color: (name: string) => string) {
  let marks: Placed[] = [];
  return {
    build(labels: LabelItem[], points: PointItem[]) {
      const element = (kind: keyof typeof MARKS, pos: Vec3, text: string, tint: string) => {
        const node = document.createElement("span");
        node.className = `space-${kind}`;
        node.textContent = text;
        const { size, weight, dx, dy } = MARKS[kind];
        Object.assign(node.style, {
          color: color(tint),
          fontSize: `${size}px`,
          fontWeight: String(weight),
          margin: `${dy}px 0 0 ${dx}px`,
        });
        return { element: node, pos };
      };
      marks = labels.map((l) => element("label", l.pos, l.text, l.style.color));
      for (const p of points) {
        const mark = element("point", p.pos, p.label ?? "", p.style.color);
        if (p.object !== null) mark.element.dataset.object = String(p.object);
        if (p.draggable) mark.element.dataset.draggable = "";
        marks.push(mark);
      }
      host().replaceChildren(...marks.map((m) => m.element));
    },

    /** Legg merkene der kameraet viser punktene. */
    place(view: SpaceRenderer) {
      for (const { element, pos } of marks) {
        const at = view.project(pos);
        element.hidden = !at.visible;
        element.style.transform = `translate(${at.x}px, ${at.y}px)`;
      }
    },
  };
}
