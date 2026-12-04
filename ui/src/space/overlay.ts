// Tekstene og punktmerkene ligger som vanlige elementer over lerretet.
import type { Vec3 } from "../spaceApi";
import type { LabelItem, PointItem, SpaceRenderer } from "./renderer";

interface Mark {
  element: HTMLElement;
  pos: Vec3;
}

export function spaceOverlay(host: () => HTMLElement, color: (name: string) => string) {
  let marks: Mark[] = [];
  return {
    build(labels: LabelItem[], points: PointItem[]) {
      const element = (className: string, pos: Vec3, text: string, tint: string) => {
        const node = document.createElement("span");
        node.className = className;
        node.textContent = text;
        node.style.color = color(tint);
        return { element: node, pos };
      };
      marks = labels.map((l) => element("space-label", l.pos, l.text, l.style.color));
      for (const p of points) {
        const mark = element("space-point", p.pos, p.label ?? "", p.style.color);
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
