// Tekstene og punktmerkene ligger som vanlige elementer over lerretet.
import type { Vec3 } from "../spaceApi";
import { MARKS, markOf, type Mark } from "./marks";
import type { LabelItem, PointItem, SpaceRenderer } from "./renderer";

interface Placed {
  element: HTMLElement;
  pos: Vec3;
}

export function spaceOverlay(host: () => HTMLElement, color: (name: string) => string) {
  let marks: Placed[] = [];
  return {
    build(labels: LabelItem[], points: PointItem[]) {
      const element = (
        kind: "label" | "point",
        mark: Mark,
        pos: Vec3,
        text: string,
        tint: string,
      ) => {
        const node = document.createElement("span");
        node.className = `space-${kind} ${mark.className}`;
        node.textContent = text;
        // Størrelse, skrift og lapp kommer fra designets klasser; her settes bare farge og plass.
        Object.assign(node.style, {
          color: kind === "point" ? "" : color(tint),
          margin: `${mark.dy}px 0 0 ${mark.dx}px`,
        });
        return { element: node, pos };
      };
      marks = labels.map((l) =>
        element("label", markOf(l.style.color), l.pos, l.text, l.style.color),
      );
      for (const p of points) {
        const mark = element("point", MARKS.point, p.pos, p.label ?? "", p.style.color);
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
