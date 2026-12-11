// Tastene i regnearket, under redigering og ellers.
import { bounds, edit, rangeName, selection, setSelection, sheetApi } from "../sheet";
import { redo, undo } from "../state";
import type { Editing, SheetEditing } from "./sheetEditing";
import { MIN_WIDTH, moved, ROW_H, type SheetDom, type SheetViewport } from "./sheetViewport";

const ARROWS: Partial<Record<string, [number, number]>> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

export function sheetKeyboard(
  view: SheetViewport,
  cell: SheetEditing,
  dom: SheetDom,
  commands: { toggleBold: () => void; openMenu: () => void },
) {
  /** Skriv inn det redigerte og gå videre. */
  function finish(dc: number, dr: number) {
    const from = cell.editing()?.at ?? selection().active;
    cell.commit();
    cell.select(moved(from, dc, dr));
    cell.focus();
  }

  /** Tastene mens en celle redigeres, også i formellinjen. */
  function editorKeys(event: KeyboardEvent, current: Editing) {
    const arrow = ARROWS[event.key];
    if (event.key === "Enter") finish(0, event.shiftKey ? -1 : 1);
    else if (event.key === "Tab") finish(event.shiftKey ? -1 : 1, 0);
    else if (event.key === "Escape") {
      cell.cancel();
      cell.focus();
    } else if (event.key === "F2" && current.mode !== "bar")
      cell.setEditing({ ...current, mode: current.mode === "edit" ? "enter" : "edit" });
    else if (arrow && current.mode === "enter" && !current.text.startsWith("=")) finish(...arrow);
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  /** Tastene i feltet over den aktive cellen. */
  function keys(event: KeyboardEvent) {
    if (event.isComposing) return;
    const command = event.metaKey || event.ctrlKey;
    const key = event.key.toLowerCase();
    // Det som står i feltet skal med når dokumentet lagres.
    if (command && key === "s") return cell.commit();
    const current = cell.editing();
    if (current) return editorKeys(event, current);

    const s = selection();
    const arrow = ARROWS[event.key];
    const page = Math.max(1, Math.floor(dom.body.clientHeight / ROW_H) - 1);
    const lastCol = view.lastCol();
    const lastRow = view.lastRow();
    /** Gå til `to`, eller utvid merkingen dit med skifttasten. */
    const go = (to: { col: number; row: number }) =>
      cell.select(event.shiftKey ? s.active : to, to);
    const from = event.shiftKey ? s.end : s.active;
    if (arrow && event.altKey && arrow[0]) {
      // Kolonnebredden uten pekeren.
      const col = s.active.col;
      const width = Math.max(MIN_WIDTH, view.widthOf(col) + 8 * arrow[0]);
      void edit(() => sheetApi.columnWidth(col, width));
    } else if (arrow && command) {
      go({
        col: arrow[0] < 0 ? 0 : arrow[0] > 0 ? lastCol : from.col,
        row: arrow[1] < 0 ? 0 : arrow[1] > 0 ? lastRow : from.row,
      });
    } else if (arrow) cell.step(arrow[0], arrow[1], event.shiftKey);
    else if (event.key === "Enter") cell.step(0, event.shiftKey ? -1 : 1, false);
    else if (event.key === "Tab") cell.step(event.shiftKey ? -1 : 1, 0, false);
    else if (event.key === "PageDown") cell.step(0, page, event.shiftKey);
    else if (event.key === "PageUp") cell.step(0, -page, event.shiftKey);
    else if (event.key === "Home") go({ col: 0, row: command ? 0 : from.row });
    else if (event.key === "End") go({ col: lastCol, row: command ? lastRow : from.row });
    else if (event.key === "F2") cell.begin("edit");
    else if (event.key === "Delete" || event.key === "Backspace") cell.clearSelection();
    else if (event.key === "Escape") dom.sink.blur();
    else if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10"))
      commands.openMenu();
    else if (command && key === "a") {
      setSelection({ active: { col: 0, row: 0 }, end: { col: lastCol, row: lastRow } });
    } else if (command && key === "b") commands.toggleBold();
    else if (command && key === "d") fillDown();
    else if (command && key === "z") (event.shiftKey ? redo : undo)();
    else if (command && key === "y") redo();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  /** Øverste rad i merkingen fylt nedover i resten av den. */
  function fillDown() {
    const b = bounds(selection());
    if (b.bottom <= b.top) return;
    const source = rangeName({
      active: { col: b.left, row: b.top },
      end: { col: b.right, row: b.top },
    });
    void edit(() => sheetApi.fill(source, true, b.bottom - b.top));
  }

  return { keys, editorKeys };
}
