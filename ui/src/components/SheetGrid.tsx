// Rutenettet: overskriftene, cellene i utsnittet, merkingen og inntastingsfeltet over den aktive
// cellen.
import { For, Show } from "solid-js";
import { t } from "../i18n";
import { leftWithWindow } from "../windowFocus";
import { cellName, COLS, columnName, edit, ROWS, selection, sheetApi } from "../sheet";
import type { sheetClipboard } from "./sheetClipboard";
import type { SheetEditing } from "./sheetEditing";
import type { SheetPointer } from "./sheetPointer";
import { ROW_H, type SheetDom, type SheetViewport } from "./sheetViewport";
import { ariaBool } from "../aria";

export default function SheetGrid(props: {
  dom: SheetDom;
  view: SheetViewport;
  cell: SheetEditing;
  pointer: SheetPointer;
  clipboard: ReturnType<typeof sheetClipboard>;
  onKeyDown: (event: KeyboardEvent) => void;
  onMenu: (at: { x: number; y: number }) => void;
}) {
  // oxlint-disable-next-line solid/reactivity -- hjelperne lages én gang i SheetPanel og byttes ikke
  const { dom, view, cell, pointer } = props;
  const editorBox = () => {
    const p = cell.editing()?.at ?? selection().active;
    return {
      left: `${view.offsets()[p.col]}px`,
      top: `${p.row * ROW_H}px`,
      "min-width": `${view.widthOf(p.col)}px`,
      height: `${ROW_H}px`,
    };
  };
  const visibleEditor = () => {
    const e = cell.editing();
    return e !== undefined && e.mode !== "bar";
  };

  return (
    <div
      class="sheet-grid"
      role="grid"
      aria-label={t("panel.sheet")}
      aria-rowcount={ROWS}
      aria-colcount={COLS}
    >
      <div class="sheet-corner" />
      <div class="sheet-columns">
        <div role="row" style={{ transform: `translateX(${-view.scroll().left}px)` }}>
          <For keyed={false} each={view.colList()}>
            {(col) => (
              <div
                role="columnheader"
                class={[
                  "sheet-head",
                  { selected: col() >= view.area().left && col() <= view.area().right },
                ]}
                style={{ left: `${view.offsets()[col()]}px`, width: `${view.widthOf(col())}px` }}
                onPointerDown={(e) => {
                  e.preventDefault();
                  if (e.button === 0) pointer.selectHeader(false, col(), e.shiftKey);
                }}
                onContextMenu={(e) => {
                  e.preventDefault();
                  pointer.selectHeader(false, col(), false);
                  props.onMenu({ x: e.clientX, y: e.clientY });
                }}
              >
                {columnName(col())}
                <span
                  class="sheet-resize"
                  aria-hidden="true"
                  title={t("sheet.resize", { column: columnName(col()) })}
                  onPointerDown={(e) => pointer.resizeStart(e, col())}
                  onDblClick={() => void edit(() => sheetApi.columnWidth(col(), null))}
                />
              </div>
            )}
          </For>
        </div>
      </div>
      <div class="sheet-rows">
        <div style={{ transform: `translateY(${-view.scroll().top}px)` }}>
          <For keyed={false} each={view.rowList()}>
            {(row) => (
              <div
                // Radnummeret leses fra radens egen overskrift.
                aria-hidden="true"
                class={[
                  "sheet-head",
                  { selected: row() >= view.area().top && row() <= view.area().bottom },
                ]}
                style={{ top: `${row() * ROW_H}px` }}
                onPointerDown={(e) => {
                  e.preventDefault();
                  if (e.button === 0) pointer.selectHeader(true, row(), e.shiftKey);
                }}
                onContextMenu={(e) => {
                  e.preventDefault();
                  pointer.selectHeader(true, row(), false);
                  props.onMenu({ x: e.clientX, y: e.clientY });
                }}
              >
                {row() + 1}
              </div>
            )}
          </For>
        </div>
      </div>
      <div ref={dom.body} class="sheet-body" onScroll={view.scrolled}>
        <div
          ref={dom.content}
          class="sheet-content"
          style={{ width: `${view.offsets()[COLS]}px`, height: `${ROWS * ROW_H}px` }}
          onPointerDown={pointer.pointerDown}
          onPointerMove={pointer.pointerMove}
          onPointerUp={pointer.pointerUp}
          onLostPointerCapture={pointer.release}
          onDblClick={pointer.doubleClick}
          onContextMenu={(e) => {
            e.preventDefault();
            props.onMenu({ x: e.clientX, y: e.clientY });
          }}
        >
          <For keyed={false} each={view.rowList()}>
            {(row) => (
              <div
                class="sheet-row"
                role="row"
                aria-rowindex={row() + 1}
                style={{ top: `${row() * ROW_H}px` }}
              >
                <span class="visually-hidden" role="rowheader">
                  {row() + 1}
                </span>
                <For keyed={false} each={view.colList()}>
                  {(col) => {
                    const content = () => view.cellAt({ col: col(), row: row() });
                    const name = () => cellName({ col: col(), row: row() });
                    return (
                      <div
                        class={[
                          "sheet-cell",
                          content()?.kind ?? "empty",
                          `align-${content()?.align ?? "auto"}`,
                          { bold: content()?.bold },
                        ]}
                        role="gridcell"
                        data-cell={name()}
                        aria-colindex={col() + 1}
                        aria-selected={ariaBool(
                          row() >= view.area().top &&
                            row() <= view.area().bottom &&
                            col() >= view.area().left &&
                            col() <= view.area().right,
                        )}
                        title={content()?.kind === "error" ? content()?.input : undefined}
                        style={{
                          left: `${view.offsets()[col()]}px`,
                          width: `${view.widthOf(col())}px`,
                        }}
                      >
                        {content()?.text}
                      </div>
                    );
                  }}
                </For>
              </div>
            )}
          </For>
          <div class="sheet-selection" style={view.box(selection())}>
            <span class="sheet-fill" aria-hidden="true" onPointerDown={pointer.startFill} />
          </div>
          <Show when={pointer.fillTo()}>
            {(target) => <div class="sheet-preview" style={view.box(target())} />}
          </Show>
          {/* Redigeringsfeltet er den aktive cellen i rutenettet. */}
          <div role="row">
            <div role="gridcell">
              <input
                ref={dom.sink}
                type="text"
                class={["sheet-editor", { editing: visibleEditor() }]}
                style={editorBox()}
                size={Math.max(1, cell.editing()?.text.length ?? 1)}
                aria-label={t("sheet.cell", { cell: cellName(selection().active) })}
                aria-description={view.cellAt(selection().active)?.text}
                spellcheck="false"
                autocomplete="off"
                onKeyDown={(event) => props.onKeyDown(event)}
                onInput={(e) => {
                  const value = e.currentTarget.value;
                  if (cell.editing()) cell.setText(value);
                  else cell.begin("enter", value);
                }}
                onBlur={(e) => {
                  // Vindusbytte sender ikke inn; teksten blir stående i cellen.
                  if (leftWithWindow(e)) return;
                  const current = cell.editing();
                  if (!current || current.mode === "bar") return;
                  if (e.relatedTarget !== dom.bar) cell.commit();
                }}
                onCopy={(e) => {
                  if (cell.editing()) return;
                  e.preventDefault();
                  props.clipboard.copy(false, e.clipboardData);
                }}
                onCut={(e) => {
                  if (cell.editing()) return;
                  e.preventDefault();
                  props.clipboard.copy(true, e.clipboardData);
                }}
                onPaste={(e) => {
                  if (cell.editing()) return;
                  e.preventDefault();
                  props.clipboard.paste(e.clipboardData?.getData("text/plain") ?? "");
                }}
              />
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
