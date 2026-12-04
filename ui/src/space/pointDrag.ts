// Draing av et punkt i rommet: vannrett, eller loddrett med skifttasten.
import type { Vec2 } from "../api";
import { spaceApi, type Vec3 } from "../spaceApi";
import { dragSender, newGesture, release } from "../state";
import { outward, screenAxes } from "./camera";
import { orbit } from "./orbit";
import type { SpaceRenderer } from "./renderer";

export interface PointDrag {
  type: "point";
  id: number;
  gesture: number;
  pos: Vec3;
  /** Dras punktet loddrett akkurat nå? */
  vertical: boolean;
  offset: Vec3;
  last: Vec2;
}

export function pointDragging(renderer: () => SpaceRenderer | undefined) {
  const move = dragSender((id: number, pos: Vec3, units: number, gesture: number) =>
    spaceApi.movePoint(id, pos, units, gesture),
  );

  /** Planet punktet dras i: vannrett, eller loddrett mot kameraet når `vertical`. */
  function dragPlane(vertical: boolean): Vec3 {
    const [x, y] = outward(orbit());
    if (!vertical) return [0, 0, 1];
    return Math.hypot(x, y) > 0.2 ? [x, y, 0] : [0, 1, 0];
  }

  function startOffset(pos: Vec3, at: Vec2, vertical: boolean): Vec3 {
    const hit = renderer()?.meet(at[0], at[1], pos, dragPlane(vertical));
    return hit ? (pos.map((p, i) => p - hit[i]) as Vec3) : [0, 0, 0];
  }

  return {
    start(id: number, pos: Vec3, at: Vec2, vertical: boolean): PointDrag {
      return {
        type: "point",
        id,
        gesture: newGesture(),
        pos: [...pos],
        vertical,
        offset: startOffset(pos, at, vertical),
        last: at,
      };
    },

    /** Pekeren er flyttet til `at`; `current` oppdateres. */
    follow(current: PointDrag, at: Vec2, vertical: boolean) {
      const view = renderer();
      if (!view) return;
      if (vertical !== current.vertical) {
        current.vertical = vertical;
        current.offset = startOffset(current.pos, current.last, vertical);
      }
      const units = view.unitsPerPx(current.pos);
      const hit = view.meet(at[0], at[1], current.pos, dragPlane(vertical));
      const next: Vec3 = [...current.pos];
      if (hit) {
        const target = hit.map((h, i) => h + current.offset[i]);
        if (vertical) next[2] = target[2];
        else [next[0], next[1]] = [target[0], target[1]];
      } else {
        // Sett langs planet: følg pekeren i skjermretningene i stedet.
        const { right, up } = screenAxes(orbit());
        const [dx, dy] = [at[0] - current.last[0], at[1] - current.last[1]];
        if (vertical) next[2] -= dy * units;
        else {
          next[0] += (right[0] * dx - up[0] * dy) * units;
          next[1] += (right[1] * dx - up[1] * dy) * units;
        }
      }
      current.pos = next;
      current.last = at;
      void move(current.id, next, units, current.gesture);
    },

    end(current: PointDrag) {
      void release(move, current.gesture);
    },
  };
}
