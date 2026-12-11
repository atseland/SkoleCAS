// Pekeren i regnearket: merking, cellereferanser, utfylling, overskrifter og kolonnebredde.
import { createSignal } from "solid-js";
import {
  bounds,
  cellName,
  edit,
  rangeName,
  selection,
  setSelection,
  sheetApi,
  type Pos,
  type Selection,
} from "../sheet";
import type { SheetEditing } from "./sheetEditing";
import { MIN_WIDTH, type SheetDom, type SheetViewport } from "./sheetViewport";

const MAX_WIDTH = 800;
/** Etter disse tegnene i en formel setter et klikk inn en cellereferanse. */
const WANTS_REFERENCE = /[=+\-*/^(;,<>:]\s*$/;

type Drag = { type: "select" } | { type: "reference"; base: string; from: Pos } | { type: "fill" };

export type SheetPointer = ReturnType<typeof sheetPointer>;

export function sheetPointer(
  view: SheetViewport,
  cell: SheetEditing,
  dom: SheetDom,
  closeMenu: () => void,
) {
  /** Merkingen utfyllingen vil gi. */
  const [fillTo, setFillTo] = createSignal<Selection>();
  let drag: Drag | undefined;

  function pointerDown(event: PointerEvent) {
    if (event.target === dom.sink && cell.editing()) return;
    const at = view.positionOf(event);
    const current = cell.editing();
    event.preventDefault();
    closeMenu();
    if (event.button !== 0) {
      const b = view.area();
      const inside = at.col >= b.left && at.col <= b.right && at.row >= b.top && at.row <= b.bottom;
      if (!inside) {
        cell.commit();
        setSelection({ active: at, end: at });
      }
      cell.focus();
      return;
    }
    dom.content.setPointerCapture(event.pointerId);
    if (current && current.text.startsWith("=") && WANTS_REFERENCE.test(current.text)) {
      drag = { type: "reference", base: current.text, from: at };
      cell.setText(current.text + cellName(at));
      return;
    }
    cell.commit();
    drag = { type: "select" };
    setSelection({ active: event.shiftKey ? selection().active : at, end: at });
    cell.focus();
  }

  function startFill(event: PointerEvent) {
    event.preventDefault();
    event.stopPropagation();
    cell.commit();
    dom.content.setPointerCapture(event.pointerId);
    drag = { type: "fill" };
  }

  /** Merkingen utvidet nedover eller mot høyre til `to`. */
  function filled(to: Pos): Selection | undefined {
    const b = view.area();
    const down = to.row - b.bottom;
    const right = to.col - b.right;
    if (down <= 0 && right <= 0) return undefined;
    const end = down >= right ? { col: b.right, row: to.row } : { col: to.col, row: b.bottom };
    return { active: { col: b.left, row: b.top }, end };
  }

  function pointerMove(event: PointerEvent) {
    if (!drag) return;
    const at = view.positionOf(event);
    if (drag.type === "fill") setFillTo(filled(at));
    else if (drag.type === "reference") {
      cell.setText(drag.base + rangeName({ active: drag.from, end: at }));
    } else {
      const s = selection();
      if (at.col !== s.end.col || at.row !== s.end.row) cell.select(s.active, at);
    }
  }

  function pointerUp() {
    const target = fillTo();
    if (drag?.type === "fill" && target) {
      const source = rangeName(selection());
      const b = view.area();
      const to = bounds(target);
      const down = to.bottom > b.bottom;
      const count = down ? to.bottom - b.bottom : to.right - b.right;
      void edit(() => sheetApi.fill(source, down, count));
      setSelection(target);
    }
    if (drag && drag.type !== "reference") cell.focus();
    release();
  }

  /** Pekeren er sluppet eller mistet. */
  function release() {
    drag = undefined;
    setFillTo(undefined);
  }

  function doubleClick(event: MouseEvent) {
    if (cell.editing()) return;
    const at = view.positionOf(event);
    setSelection({ active: at, end: at });
    cell.begin("edit", undefined, at);
    cell.focus();
  }

  function selectHeader(rows: boolean, index: number, extend: boolean) {
    cell.commit();
    const lastCol = view.lastCol();
    const lastRow = view.lastRow();
    const from = extend
      ? selection().active
      : rows
        ? { col: 0, row: index }
        : { col: index, row: 0 };
    setSelection({
      active: from,
      end: rows ? { col: lastCol, row: index } : { col: index, row: lastRow },
    });
    cell.focus();
  }

  function resizeStart(event: PointerEvent, col: number) {
    event.preventDefault();
    event.stopPropagation();
    const handle = event.currentTarget as HTMLElement;
    handle.setPointerCapture(event.pointerId);
    const origin = event.clientX;
    const width = view.widthOf(col);
    const move = (e: PointerEvent) => {
      const dragged = Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, width + e.clientX - origin));
      view.setResizing({ col, width: Math.round(dragged) });
    };
    const done = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("lostpointercapture", done);
      const next = view.resizing();
      if (!next) return;
      void edit(() => sheetApi.columnWidth(col, next.width)).then(() =>
        view.setResizing(undefined),
      );
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("lostpointercapture", done);
  }

  return {
    fillTo,
    pointerDown,
    pointerMove,
    pointerUp,
    release,
    doubleClick,
    startFill,
    selectHeader,
    resizeStart,
  };
}
