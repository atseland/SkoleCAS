// Regnearket: et rutenett som bare tegner cellene i utsnittet. Alt innhold ligger i Rust.
//
// Ett inntastingsfelt ligger over den aktive cellen. Det har fokus hele tiden, er usynlig til man
// begynner å skrive, og tar imot taster og utklippstavle.
import type { EngineError } from "../api";
import {
  batch,
  createEffect,
  createMemo,
  createSignal,
  Index,
  on,
  onCleanup,
  onMount,
  Show,
  untrack,
} from "solid-js";
// --- flyt ---
import { documentEpoch, onNewDocument } from "../documentScope";
import { flowApi } from "../flow";
// --- /flyt ---
import { allowPaste, copiedInside } from "../exam";
import { t } from "../i18n";
import {
  bounds,
  cellName,
  COLS,
  columnName,
  edit,
  inOrder,
  parseSelection,
  rangeName,
  ROWS,
  scrollMemory,
  selection,
  setSelection,
  setSheetProblem,
  setStatsRequest,
  settled,
  sheetApi,
  sheetErrorText,
  sheetProblem,
  commaRange,
  setCommaRange,
  statsRequest,
  type CellDto,
  type Pos,
  type Selection,
  type SheetView,
  type StatsRequest,
} from "../sheet";
import { change, fail, redo, calmRevision,
  revision, undo } from "../state";
import "../styles/sheet.css";
import ContextMenu, { type MenuItem } from "./ContextMenu";
import SheetStatsDialog from "./SheetStatsDialog";
import { newest } from "../queue";

const ROW_H = 24;
const WIDTH = 88;
const MIN_WIDTH = 32;
/** Utsnittet hentes i blokker, så små rullinger ikke gir nye forespørsler. */
const ROW_BLOCK = 20;
const COL_BLOCK = 4;
/** Største merking som hentes på forhånd til utklippstavlen. */
const PREFETCH = 20_000;
/** Etter disse tegnene i en formel setter et klikk inn en cellereferanse. */
const WANTS_REFERENCE = /[=+\-*/^(;,<>:]\s*$/;

type Mode = "enter" | "edit" | "bar";
interface Editing {
  at: Pos;
  mode: Mode;
  text: string;
}
type Drag =
  | { type: "select" }
  | { type: "reference"; base: string; from: Pos }
  | { type: "fill" };

const clamp = (v: number, max: number) => Math.max(0, Math.min(max, v));
const normalize = (text: string) => text.replace(/\r\n?/g, "\n").replace(/\n$/, "");

export default function SheetPanel() {
  let body!: HTMLDivElement;
  let content!: HTMLDivElement;
  let sink!: HTMLInputElement;
  let bar!: HTMLInputElement;
  const [view, setView] = createSignal<SheetView>({ cells: [], usedRows: 0, usedCols: 0, widths: [] });
  const [scroll, setScroll] = createSignal({ ...scrollMemory });
  const [size, setSize] = createSignal({ width: 600, height: 400 });
  const [editing, setEditing] = createSignal<Editing>();
  const [resizing, setResizing] = createSignal<{ col: number; width: number }>();
  const [fillTo, setFillTo] = createSignal<Selection>();
  const [menu, setMenu] = createSignal<{ x: number; y: number }>();
  const [address, setAddress] = createSignal<string>();
  let drag: Drag | undefined;
  // --- flyt --- Det halvskrevne hører til dokumentet; byttes det ut, skal det ikke skrives dit.
  onCleanup(onNewDocument(() => setEditing(undefined)));

  // ---- Mål -----------------------------------------------------------------------------------

  const widths = createMemo(() => {
    const map = new Map(view().widths);
    const live = resizing();
    if (live) map.set(live.col, live.width);
    return map;
  });
  const widthOf = (col: number) => widths().get(col) ?? WIDTH;
  /** Venstre kant for hver kolonne, og til slutt hele bredden. */
  const offsets = createMemo(() => {
    const out = new Array<number>(COLS + 1);
    out[0] = 0;
    for (let col = 0; col < COLS; col++) out[col + 1] = out[col] + widthOf(col);
    return out;
  });
  function columnAt(x: number) {
    const edges = offsets();
    let low = 0;
    let high = COLS - 1;
    while (low < high) {
      const mid = (low + high + 1) >> 1;
      if (edges[mid] <= x) low = mid;
      else high = mid - 1;
    }
    return low;
  }

  const same = (a: number[], b: number[]) => a.every((v, i) => v === b[i]);
  /** `[første rad, antall rader, første kolonne, antall kolonner]` som tegnes. */
  const window_ = createMemo(
    () => {
      const { left, top } = scroll();
      const { width, height } = size();
      const row = Math.max(0, (Math.floor(top / ROW_H / ROW_BLOCK) - 1) * ROW_BLOCK);
      const rows = Math.min(ROWS - row, Math.ceil(height / ROW_H) + 3 * ROW_BLOCK);
      const first = columnAt(left);
      const col = Math.max(0, (Math.floor(first / COL_BLOCK) - 1) * COL_BLOCK);
      const cols = Math.min(COLS - col, columnAt(left + width) - col + 2 * COL_BLOCK);
      return [row, rows, col, cols];
    },
    undefined,
    { equals: same },
  );
  const range = (from: number, count: number) => Array.from({ length: count }, (_, i) => from + i);
  const rowList = createMemo(() => range(window_()[0], window_()[1]));
  const colList = createMemo(() => range(window_()[2], window_()[3]));

  /** Utsnittet [`view`] gjelder; det ligger etter [`window_`] rett etter rulling. */
  const [loaded, setLoaded] = createSignal<number[]>();
  const ask = newest();
  createEffect(() => {
    const asked = window_();
    const [row, rows, col, cols] = asked;
    revision();
    const current = ask();
    sheetApi
      .view(row, rows, col, cols)
      .then((next) => {
        if (!current()) return;
        batch(() => {
          setView(next);
          setLoaded(asked);
        });
      })
      .catch(fail);
  });

  const cells = createMemo(() => new Map(view().cells.map((c) => [c.row * COLS + c.col, c])));
  const cellAt = (p: Pos): CellDto | undefined => cells().get(p.row * COLS + p.col);

  // Råteksten i den aktive cellen: fra utsnittet, eller hentet for seg når den er rullet ut av det.
  const [known, setKnown] = createSignal({ name: "", input: "" });
  const within = (area: number[] | undefined, { col, row }: Pos) => {
    if (!area) return false;
    const [first, rows, left, cols] = area;
    return row >= first && row < first + rows && col >= left && col < left + cols;
  };
  createEffect(() => {
    const active = selection().active;
    if (!within(loaded(), active)) return;
    setKnown({ name: cellName(active), input: cellAt(active)?.input ?? "" });
  });
  createEffect(() => {
    const { col, row } = selection().active;
    const name = cellName({ col, row });
    if (within(window_(), { col, row })) return;
    revision();
    sheetApi
      .view(row, 1, col, 1)
      .then((v) => {
        if (name === cellName(selection().active)) setKnown({ name, input: v.cells[0]?.input ?? "" });
      })
      .catch(fail);
  });
  const inputOf = (p: Pos) => {
    const hit = known();
    return hit.name === cellName(p) ? hit.input : (cellAt(p)?.input ?? "");
  };

  // ---- Merking og rulling --------------------------------------------------------------------

  const area = createMemo(() => bounds(selection()));
  const box = (s: Selection) => {
    const b = bounds(s);
    return {
      left: `${offsets()[b.left]}px`,
      top: `${b.top * ROW_H}px`,
      width: `${offsets()[b.right + 1] - offsets()[b.left]}px`,
      height: `${(b.bottom - b.top + 1) * ROW_H}px`,
    };
  };

  function reveal(p: Pos) {
    const left = offsets()[p.col];
    const right = offsets()[p.col + 1];
    const top = p.row * ROW_H;
    if (left < body.scrollLeft) body.scrollLeft = left;
    else if (right > body.scrollLeft + body.clientWidth) body.scrollLeft = right - body.clientWidth;
    if (top < body.scrollTop) body.scrollTop = top;
    else if (top + ROW_H > body.scrollTop + body.clientHeight)
      body.scrollTop = top + ROW_H - body.clientHeight;
  }

  function select(active: Pos, end: Pos = active) {
    setSelection({ active, end });
    reveal(end);
  }

  const moved = (p: Pos, dc: number, dr: number): Pos => ({
    col: clamp(p.col + dc, COLS - 1),
    row: clamp(p.row + dr, ROWS - 1),
  });

  function step(dc: number, dr: number, extend: boolean) {
    const s = selection();
    if (extend) select(s.active, moved(s.end, dc, dr));
    else select(moved(s.active, dc, dr));
  }

  const focus = () => sink.focus({ preventScroll: true });

  // ---- Redigering ----------------------------------------------------------------------------

  function begin(mode: Mode, text?: string) {
    const at = selection().active;
    reveal(at);
    const value = text ?? inputOf(at);
    setSelection({ active: at, end: at });
    setEditing({ at, mode, text: value });
  }

  const setText = (text: string) => setEditing((e) => e && { ...e, text });

  function commit() {
    const current = editing();
    if (!current) return;
    setEditing(undefined);
    const name = cellName(current.at);
    setKnown({ name, input: current.text });
    void edit(() => sheetApi.set(name, current.text));
  }

  function cancel() {
    setEditing(undefined);
  }

  const clearSelection = () => {
    const range = rangeName(selection());
    void edit(() => sheetApi.clear(range));
  };

  // Feltet er tomt når det ikke redigeres, så neste tegn starter fra blankt.
  createEffect(() => {
    const e = editing();
    const value = e && e.mode !== "bar" ? e.text : "";
    if (sink.value !== value) sink.value = value;
  });

  // ---- Utklippstavlen ------------------------------------------------------------------------

  let prefetched: { range: string; at: number; values: string; inputs: string } | undefined;
  createEffect(() => {
    const range = rangeName(selection());
    const b = area();
    // Hentes ikke på nytt for hvert bilde; et bilde fra før en endring brukes ikke.
    calmRevision();
    const at = untrack(revision);
    prefetched = undefined;
    if ((b.right - b.left + 1) * (b.bottom - b.top + 1) > PREFETCH) return;
    void settled().then(() =>
      Promise.all([sheetApi.copy(range, false), sheetApi.copy(range, true)])
        .then(([values, inputs]) => {
          if (range === rangeName(selection())) prefetched = { range, at, values, inputs };
        })
        .catch(fail),
    );
  });

  // --- flyt --- Rust tar et øyeblikksbilde av cellene når de kopieres, og innlimingen går fra det.
  function copy(cut: boolean, data?: DataTransfer | null) {
    const range = rangeName(selection());
    // Bildet tas i køen foran tømmingen, så en klipping får med innholdet.
    const take = () => inOrder(() => flowApi.sheetClip(range, cut));
    const clear = () => cut && void edit(() => sheetApi.clear(range));
    if (data && prefetched?.range === range && prefetched.at === revision()) {
      data.setData("text/plain", cut ? prefetched.inputs : prefetched.values);
      void take().catch(fail);
      clear();
      return;
    }
    void take().then(async (text) => {
      try {
        await navigator.clipboard.writeText(text);
      } catch {
        setSheetProblem(t("sheet.clipboard"));
        return;
      }
      copiedInside(text);
      clear();
    }, fail);
  }

  function paste(text: string) {
    if (!text) return;
    const s = selection();
    const b = bounds(s);
    const lines = normalize(text).split("\n");
    const width = Math.max(...lines.map((l) => l.split("\t").length));
    const destination = rangeName(s);
    const from = { col: b.left, row: b.top };
    const to = moved(from, width - 1, lines.length - 1);
    // --- flyt --- Rust limer fra øyeblikksbildet når teksten er den som ble kopiert her.
    void edit(
      () => flowApi.sheetPasteClip(destination, text),
      rangeName({ active: from, end: to }),
    );
    setSelection({
      active: from,
      end: { col: Math.max(to.col, b.right), row: Math.max(to.row, b.bottom) },
    });
  }

  const pasteFromClipboard = () =>
    navigator.clipboard.readText().then(
      // Utklippstavlen leses direkte her, så eksamenssperren må spørres.
      (text) => void (allowPaste(text) && paste(text)),
      () => setSheetProblem(t("sheet.clipboard")),
    );

  // ---- Kommandoer ----------------------------------------------------------------------------

  function structure(rows: boolean, remove: boolean) {
    const b = area();
    const at = rows ? b.top : b.left;
    const count = rows ? b.bottom - b.top + 1 : b.right - b.left + 1;
    void edit(() => sheetApi.structure(rows, remove, at, count));
  }

  async function makeList(points: boolean) {
    const range = rangeName(selection());
    await settled();
    const result = await change(sheetApi.makeList(range, points));
    if (result?.status === "error") setSheetProblem(result.message);
    else setSheetProblem(undefined);
  }

  async function statistics(mode: "one" | "two") {
    const range = rangeName(selection());
    const b = area();
    const born = documentEpoch();
    await settled();
    const request = await suggested(range, b.right - b.left + 1, mode);
    if (born === documentEpoch()) setStatsRequest(request);
  }

  // --- flyt --- To tallkolonner er x og y, ikke ett datasett.
  async function suggested(range: string, width: number, mode: "one" | "two"): Promise<StatsRequest> {
    if (mode === "two" || width < 2) return { range, mode };
    try {
      const numeric = await flowApi.statsColumns(range);
      if (width === 2 && numeric.length === 2) return { range, mode: "two" };
      if (numeric.length === 1) {
        const { top, bottom } = bounds(parseSelection(range)!);
        const col = numeric[0];
        const part = rangeName({ active: { col, row: top }, end: { col, row: bottom } });
        return { range, mode, part };
      }
    } catch (reason) {
      fail(reason);
    }
    return { range, mode };
  }

  async function fileCommand(command: "import" | "export") {
    await settled();
    const { active } = selection();
    let notice: EngineError | null | undefined;
    setCommaRange(undefined);
    try {
      if (command === "import") notice = (await sheetApi.importCsv(cellName(active))).notice;
      else await sheetApi.exportCsv();
      setSheetProblem(notice ? sheetErrorText(notice) : undefined);
    } catch (reason) {
      setSheetProblem(t("sheet.csvFailed", { reason: String(reason) }));
    }
    await change(Promise.resolve());
    if (!notice) return;
    // Det som ble lest inn, ligger nedenfor og til høyre for cellen det ble satt inn i.
    const end = {
      col: Math.max(active.col, view().usedCols - 1),
      row: Math.max(active.row, view().usedRows - 1),
    };
    setCommaRange(rangeName({ active, end }));
  }

  function toggleBold() {
    const range = rangeName(selection());
    const bold = !cellAt(selection().active)?.bold;
    void edit(() => sheetApi.bold(range, bold));
  }

  const twoColumns = () => area().right - area().left === 1;

  function menuItems(): MenuItem[] {
    const items: (MenuItem | false)[] = [
      { label: t("sheet.cut"), run: () => copy(true) },
      { label: t("sheet.copy"), run: () => copy(false) },
      { label: t("sheet.paste"), run: () => void pasteFromClipboard() },
      { label: t("sheet.clear"), run: clearSelection },
      { label: t("sheet.insertRow"), run: () => structure(true, false) },
      { label: t("sheet.deleteRow"), run: () => structure(true, true) },
      { label: t("sheet.insertColumn"), run: () => structure(false, false) },
      { label: t("sheet.deleteColumn"), run: () => structure(false, true) },
      { label: t("sheet.bold"), run: toggleBold },
      { label: t("sheet.makeList"), run: () => void makeList(false) },
      twoColumns() && { label: t("sheet.makePoints"), run: () => void makeList(true) },
      { label: t("sheet.statistics"), run: () => void statistics("one") },
      twoColumns() && { label: t("sheet.regression"), run: () => void statistics("two") },
    ];
    return items.filter((i): i is MenuItem => i !== false);
  }

  function menuAtActive() {
    const p = selection().active;
    reveal(p);
    const rect = content.getBoundingClientRect();
    setMenu({ x: rect.left + offsets()[p.col] + 16, y: rect.top + (p.row + 1) * ROW_H });
  }

  // ---- Tastatur ------------------------------------------------------------------------------

  const ARROWS: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  };

  function finish(dc: number, dr: number) {
    const from = editing()?.at ?? selection().active;
    commit();
    select(moved(from, dc, dr));
    focus();
  }

  function editorKeys(event: KeyboardEvent, current: Editing) {
    const arrow = ARROWS[event.key];
    if (event.key === "Enter") finish(0, event.shiftKey ? -1 : 1);
    else if (event.key === "Tab") finish(event.shiftKey ? -1 : 1, 0);
    else if (event.key === "Escape") {
      cancel();
      focus();
    } else if (event.key === "F2" && current.mode !== "bar")
      setEditing({ ...current, mode: current.mode === "edit" ? "enter" : "edit" });
    else if (arrow && current.mode === "enter" && !current.text.startsWith("=")) finish(...arrow);
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  function keys(event: KeyboardEvent) {
    if (event.isComposing) return;
    const command = event.metaKey || event.ctrlKey;
    const key = event.key.toLowerCase();
    // Det som står i feltet skal med når dokumentet lagres.
    if (command && key === "s") return commit();
    const current = editing();
    if (current) return editorKeys(event, current);

    const s = selection();
    const arrow = ARROWS[event.key];
    const page = Math.max(1, Math.floor(body.clientHeight / ROW_H) - 1);
    const lastCol = Math.max(0, view().usedCols - 1);
    const lastRow = Math.max(0, view().usedRows - 1);
    if (arrow && event.altKey && arrow[0]) {
      // Kolonnebredden uten pekeren.
      const col = s.active.col;
      const width = Math.max(MIN_WIDTH, widthOf(col) + 8 * arrow[0]);
      void edit(() => sheetApi.columnWidth(col, width));
    } else if (arrow && command) {
      const from = event.shiftKey ? s.end : s.active;
      const to = {
        col: arrow[0] < 0 ? 0 : arrow[0] > 0 ? lastCol : from.col,
        row: arrow[1] < 0 ? 0 : arrow[1] > 0 ? lastRow : from.row,
      };
      select(event.shiftKey ? s.active : to, to);
    } else if (arrow) step(arrow[0], arrow[1], event.shiftKey);
    else if (event.key === "Enter") step(0, event.shiftKey ? -1 : 1, false);
    else if (event.key === "Tab") step(event.shiftKey ? -1 : 1, 0, false);
    else if (event.key === "PageDown") step(0, page, event.shiftKey);
    else if (event.key === "PageUp") step(0, -page, event.shiftKey);
    else if (event.key === "Home") {
      const to = { col: 0, row: command ? 0 : (event.shiftKey ? s.end : s.active).row };
      select(event.shiftKey ? s.active : to, to);
    } else if (event.key === "End") {
      const to = { col: lastCol, row: command ? lastRow : (event.shiftKey ? s.end : s.active).row };
      select(event.shiftKey ? s.active : to, to);
    } else if (event.key === "F2") begin("edit");
    else if (event.key === "Delete" || event.key === "Backspace") clearSelection();
    else if (event.key === "Escape") sink.blur();
    else if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) menuAtActive();
    else if (command && key === "a") {
      setSelection({ active: { col: 0, row: 0 }, end: { col: lastCol, row: lastRow } });
    } else if (command && key === "b") toggleBold();
    else if (command && key === "d") {
      const b = area();
      if (b.bottom > b.top) {
        const source = rangeName({ active: { col: b.left, row: b.top }, end: { col: b.right, row: b.top } });
        void edit(() => sheetApi.fill(source, true, b.bottom - b.top));
      }
    } else if (command && key === "z") (event.shiftKey ? redo : undo)();
    else if (command && key === "y") redo();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  // ---- Peker ---------------------------------------------------------------------------------

  function positionOf(event: MouseEvent): Pos {
    const rect = content.getBoundingClientRect();
    return {
      col: columnAt(Math.max(0, event.clientX - rect.left)),
      row: clamp(Math.floor((event.clientY - rect.top) / ROW_H), ROWS - 1),
    };
  }

  function pointerDown(event: PointerEvent) {
    if (event.target === sink && editing()) return;
    const at = positionOf(event);
    const current = editing();
    event.preventDefault();
    setMenu(undefined);
    if (event.button !== 0) {
      const b = area();
      const inside = at.col >= b.left && at.col <= b.right && at.row >= b.top && at.row <= b.bottom;
      if (!inside) {
        commit();
        setSelection({ active: at, end: at });
      }
      focus();
      return;
    }
    content.setPointerCapture(event.pointerId);
    if (current && current.text.startsWith("=") && WANTS_REFERENCE.test(current.text)) {
      drag = { type: "reference", base: current.text, from: at };
      setText(current.text + cellName(at));
      return;
    }
    commit();
    drag = { type: "select" };
    setSelection({ active: event.shiftKey ? selection().active : at, end: at });
    focus();
  }

  function startFill(event: PointerEvent) {
    event.preventDefault();
    event.stopPropagation();
    commit();
    content.setPointerCapture(event.pointerId);
    drag = { type: "fill" };
  }

  /** Merkingen utvidet nedover eller mot høyre til `to`. */
  function filled(to: Pos): Selection | undefined {
    const b = area();
    const down = to.row - b.bottom;
    const right = to.col - b.right;
    if (down <= 0 && right <= 0) return undefined;
    const end = down >= right ? { col: b.right, row: to.row } : { col: to.col, row: b.bottom };
    return { active: { col: b.left, row: b.top }, end };
  }

  function pointerMove(event: PointerEvent) {
    if (!drag) return;
    const at = positionOf(event);
    if (drag.type === "fill") setFillTo(filled(at));
    else if (drag.type === "reference") {
      setText(drag.base + rangeName({ active: drag.from, end: at }));
    } else {
      const s = selection();
      if (at.col !== s.end.col || at.row !== s.end.row) select(s.active, at);
    }
  }

  function pointerUp() {
    const target = fillTo();
    if (drag?.type === "fill" && target) {
      const source = rangeName(selection());
      const b = area();
      const to = bounds(target);
      const down = to.bottom > b.bottom;
      const count = down ? to.bottom - b.bottom : to.right - b.right;
      void edit(() => sheetApi.fill(source, down, count));
      setSelection(target);
    }
    if (drag && drag.type !== "reference") focus();
    drag = undefined;
    setFillTo(undefined);
  }

  function selectHeader(rows: boolean, index: number, extend: boolean) {
    commit();
    const lastCol = Math.max(0, view().usedCols - 1);
    const lastRow = Math.max(0, view().usedRows - 1);
    const from = extend ? selection().active : rows ? { col: 0, row: index } : { col: index, row: 0 };
    setSelection({
      active: from,
      end: rows ? { col: lastCol, row: index } : { col: index, row: lastRow },
    });
    focus();
  }

  function resizeStart(event: PointerEvent, col: number) {
    event.preventDefault();
    event.stopPropagation();
    const handle = event.currentTarget as HTMLElement;
    handle.setPointerCapture(event.pointerId);
    const origin = event.clientX;
    const width = widthOf(col);
    const move = (e: PointerEvent) =>
      setResizing({ col, width: Math.round(Math.max(MIN_WIDTH, Math.min(800, width + e.clientX - origin))) });
    const done = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("lostpointercapture", done);
      const next = resizing();
      if (!next) return;
      void edit(() => sheetApi.columnWidth(col, next.width)).then(() => setResizing(undefined));
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("lostpointercapture", done);
  }

  // ---- Navneboksen ---------------------------------------------------------------------------

  function goTo(event: KeyboardEvent) {
    if (event.key === "Escape") {
      setAddress(undefined);
      return focus();
    }
    if (event.key !== "Enter") return;
    event.preventDefault();
    const next = parseSelection(address() ?? "");
    setAddress(undefined);
    if (!next) return;
    setSelection(next);
    reveal(next.active);
    focus();
  }

  onMount(() => {
    body.scrollLeft = scrollMemory.left;
    body.scrollTop = scrollMemory.top;
    const observer = new ResizeObserver(() =>
      setSize({ width: body.clientWidth, height: body.clientHeight }),
    );
    observer.observe(body);
    onCleanup(() => {
      observer.disconnect();
      commit();
      setStatsRequest(undefined);
    });
  });

  // Menyen gjaldt innholdet slik det var.
  createEffect(on(revision, () => setMenu(undefined), { defer: true }));

  const activeName = () => cellName(selection().active);
  const editorBox = () => {
    const p = editing()?.at ?? selection().active;
    return {
      left: `${offsets()[p.col]}px`,
      top: `${p.row * ROW_H}px`,
      "min-width": `${widthOf(p.col)}px`,
      height: `${ROW_H}px`,
    };
  };
  const visibleEditor = () => {
    const e = editing();
    return e !== undefined && e.mode !== "bar";
  };

  return (
    <div class="panel-body sheet">
      <div class="sheet-tools" role="toolbar" aria-label={t("sheet.toolbar")}>
        <button type="button" onClick={() => void fileCommand("import")}>
          {t("sheet.import")}
        </button>
        <button type="button" onClick={() => void fileCommand("export")}>
          {t("sheet.export")}
        </button>
        <button type="button" onClick={() => void statistics("one")}>
          {t("sheet.statistics")}
        </button>
        <button
          type="button"
          disabled={!twoColumns()}
          title={twoColumns() ? undefined : t("flow.regressionNeedsTwo")}
          onClick={() => void statistics("two")}
        >
          {t("sheet.regression")}
        </button>
      </div>
      <div class="sheet-bar">
        <input
          type="text"
          class="sheet-address"
          aria-label={t("sheet.address")}
          value={address() ?? rangeName(selection())}
          onInput={(e) => setAddress(e.currentTarget.value)}
          onKeyDown={goTo}
          onBlur={() => setAddress(undefined)}
          spellcheck={false}
          autocomplete="off"
        />
        <input
          ref={bar}
          type="text"
          // --- help ---
          data-complete="sheet"
          role="combobox"
          aria-autocomplete="list"
          aria-expanded="false"
          aria-controls="completions"
          class="sheet-formula"
          aria-label={t("sheet.formula")}
          value={editing()?.text ?? inputOf(selection().active)}
          onFocus={() => {
            const e = editing();
            if (e) setEditing({ ...e, mode: "bar" });
            else begin("bar");
          }}
          onInput={(e) => setText(e.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.isComposing) return;
            const current = editing();
            if (current) editorKeys(event, current);
          }}
          onBlur={(event) => event.relatedTarget !== sink && commit()}
          spellcheck={false}
          autocomplete="off"
        />
      </div>
      <Show when={sheetProblem()}>
        <p class="error" role="alert">
          {sheetProblem()}
          <Show when={commaRange()}>
            {(range) => (
              <button type="button" onClick={() => void edit(() => sheetApi.usePoints(range()))}>
                {t("sheet.usePoints")}
              </button>
            )}
          </Show>
        </p>
      </Show>
      <div class="sheet-grid" role="grid" aria-label={t("panel.sheet")} aria-rowcount={ROWS} aria-colcount={COLS}>
        <div class="sheet-corner" />
        <div class="sheet-columns">
          <div role="row" style={{ transform: `translateX(${-scroll().left}px)` }}>
            <Index each={colList()}>
              {(col) => (
                <div
                  class="sheet-head"
                  role="columnheader"
                  classList={{ selected: col() >= area().left && col() <= area().right }}
                  style={{ left: `${offsets()[col()]}px`, width: `${widthOf(col())}px` }}
                  onPointerDown={(e) => {
                    e.preventDefault();
                    if (e.button === 0) selectHeader(false, col(), e.shiftKey);
                  }}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    selectHeader(false, col(), false);
                    setMenu({ x: e.clientX, y: e.clientY });
                  }}
                >
                  {columnName(col())}
                  <span
                    class="sheet-resize"
                    aria-hidden="true"
                    title={t("sheet.resize", { column: columnName(col()) })}
                    onPointerDown={(e) => resizeStart(e, col())}
                    onDblClick={() => void edit(() => sheetApi.columnWidth(col(), null))}
                  />
                </div>
              )}
            </Index>
          </div>
        </div>
        <div class="sheet-rows">
          <div style={{ transform: `translateY(${-scroll().top}px)` }}>
            <Index each={rowList()}>
              {(row) => (
                <div
                  class="sheet-head"
                  // --- a11y --- Radnummeret leses fra radens egen overskrift.
                  aria-hidden="true"
                  classList={{ selected: row() >= area().top && row() <= area().bottom }}
                  style={{ top: `${row() * ROW_H}px` }}
                  onPointerDown={(e) => {
                    e.preventDefault();
                    if (e.button === 0) selectHeader(true, row(), e.shiftKey);
                  }}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    selectHeader(true, row(), false);
                    setMenu({ x: e.clientX, y: e.clientY });
                  }}
                >
                  {row() + 1}
                </div>
              )}
            </Index>
          </div>
        </div>
        <div
          ref={body}
          class="sheet-body"
          onScroll={() => {
            scrollMemory.left = body.scrollLeft;
            scrollMemory.top = body.scrollTop;
            setScroll({ ...scrollMemory });
          }}
        >
          <div
            ref={content}
            class="sheet-content"
            style={{ width: `${offsets()[COLS]}px`, height: `${ROWS * ROW_H}px` }}
            onPointerDown={pointerDown}
            onPointerMove={pointerMove}
            onPointerUp={pointerUp}
            onLostPointerCapture={() => {
              drag = undefined;
              setFillTo(undefined);
            }}
            onDblClick={(e) => {
              if (editing()) return;
              setSelection({ active: positionOf(e), end: positionOf(e) });
              begin("edit");
              focus();
            }}
            onContextMenu={(e) => {
              e.preventDefault();
              setMenu({ x: e.clientX, y: e.clientY });
            }}
          >
            <Index each={rowList()}>
              {(row) => (
                <div class="sheet-row" role="row" aria-rowindex={row() + 1} style={{ top: `${row() * ROW_H}px` }}>
                  <span class="visually-hidden" role="rowheader">
                    {row() + 1}
                  </span>
                  <Index each={colList()}>
                    {(col) => {
                      const cell = () => cellAt({ col: col(), row: row() });
                      const name = () => cellName({ col: col(), row: row() });
                      return (
                        <div
                          class="sheet-cell"
                          role="gridcell"
                          data-cell={name()}
                          aria-colindex={col() + 1}
                          aria-selected={
                            row() >= area().top &&
                            row() <= area().bottom &&
                            col() >= area().left &&
                            col() <= area().right
                          }
                          classList={{
                            [cell()?.kind ?? "empty"]: true,
                            bold: cell()?.bold,
                            [`align-${cell()?.align ?? "auto"}`]: true,
                          }}
                          title={cell()?.kind === "error" ? cell()?.input : undefined}
                          style={{ left: `${offsets()[col()]}px`, width: `${widthOf(col())}px` }}
                        >
                          {cell()?.text}
                        </div>
                      );
                    }}
                  </Index>
                </div>
              )}
            </Index>
            <div class="sheet-selection" style={box(selection())}>
              <span class="sheet-fill" aria-hidden="true" onPointerDown={startFill} />
            </div>
            <Show when={fillTo()}>{(target) => <div class="sheet-preview" style={box(target())} />}</Show>
            {/* --- a11y --- Redigeringsfeltet er den aktive cellen i rutenettet. */}
            <div role="row">
              <div role="gridcell">
            <input
              ref={sink}
              type="text"
              class="sheet-editor"
              classList={{ editing: visibleEditor() }}
              style={editorBox()}
              size={Math.max(1, editing()?.text.length ?? 1)}
              aria-label={t("sheet.cell", { cell: activeName() })}
              aria-description={cellAt(selection().active)?.text}
              spellcheck={false}
              autocomplete="off"
              onKeyDown={keys}
              onInput={(e) => {
                const value = e.currentTarget.value;
                if (editing()) setText(value);
                else begin("enter", value);
              }}
              onBlur={(e) => {
                const current = editing();
                if (!current || current.mode === "bar") return;
                if (e.relatedTarget !== bar) commit();
              }}
              onCopy={(e) => {
                if (editing()) return;
                e.preventDefault();
                copy(false, e.clipboardData);
              }}
              onCut={(e) => {
                if (editing()) return;
                e.preventDefault();
                copy(true, e.clipboardData);
              }}
              onPaste={(e) => {
                if (editing()) return;
                e.preventDefault();
                paste(e.clipboardData?.getData("text/plain") ?? "");
              }}
            />
              </div>
            </div>
          </div>
        </div>
      </div>
      <Show when={menu()}>
        {(at) => (
          <ContextMenu
            x={at().x}
            y={at().y}
            label={t("sheet.menu", { range: rangeName(selection()) })}
            items={menuItems()}
            onClose={() => setMenu(undefined)}
          />
        )}
      </Show>
      <Show when={statsRequest()} keyed>
        {(request) => <SheetStatsDialog request={request} onClose={() => setStatsRequest(undefined)} />}
      </Show>
    </div>
  );
}
