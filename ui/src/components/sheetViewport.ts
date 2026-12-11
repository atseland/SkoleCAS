// Utsnittet av regnearket: mål, rulling og cellene som hentes fra Rust.
import { createEffect, createMemo, createSignal, onSettled } from "solid-js";
import { newest } from "../queue";
import {
  bounds,
  cellName,
  COLS,
  ROWS,
  scrollMemory,
  selection,
  sheetApi,
  type CellDto,
  type Pos,
  type Selection,
  type SheetView,
} from "../sheet";
import { fail, revision } from "../state";

export const ROW_H = 40;
export const MIN_WIDTH = 32;
const WIDTH = 86;
/** Utsnittet hentes i blokker, så små rullinger ikke gir nye forespørsler. */
const ROW_BLOCK = 20;
const COL_BLOCK = 4;

/** Elementene delene av regnearket deler. */
export interface SheetDom {
  /** Rulleflaten. */
  body: HTMLDivElement;
  /** Hele rutenettet inne i den. */
  content: HTMLDivElement;
  /** Inntastingsfeltet over den aktive cellen. */
  sink: HTMLInputElement;
  /** Formellinjen. */
  bar: HTMLInputElement;
}

export const clamp = (v: number, max: number) => Math.max(0, Math.min(max, v));

/** Cellen `dc` kolonner og `dr` rader fra `p`, innenfor arket. */
export const moved = (p: Pos, dc: number, dr: number): Pos => ({
  col: clamp(p.col + dc, COLS - 1),
  row: clamp(p.row + dr, ROWS - 1),
});

export type SheetViewport = ReturnType<typeof sheetViewport>;

export function sheetViewport(dom: SheetDom) {
  const [view, setView] = createSignal<SheetView>({
    cells: [],
    usedRows: 0,
    usedCols: 0,
    widths: [],
  });
  const [scroll, setScroll] = createSignal({ ...scrollMemory });
  const [size, setSize] = createSignal({ width: 600, height: 400 });
  /** Bredden mens en kolonnekant dras. */
  const [resizing, setResizing] = createSignal<{ col: number; width: number }>();

  // Mål.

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

  const same = (a: number[] | undefined, b: number[] | undefined) =>
    !!a && !!b && a.every((v, i) => v === b[i]);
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
    { equals: same },
  );
  const range = (from: number, count: number) => Array.from({ length: count }, (_, i) => from + i);
  const rowList = createMemo(() => range(window_()[0], window_()[1]));
  const colList = createMemo(() => range(window_()[2], window_()[3]));

  // Innholdet.

  /** Utsnittet [`view`] gjelder; det ligger etter [`window_`] rett etter rulling. */
  const [loaded, setLoaded] = createSignal<number[]>();
  const ask = newest();
  createEffect(
    () => {
      revision();
      return window_();
    },
    (asked) => {
      const [row, rows, col, cols] = asked;
      const current = ask();
      sheetApi
        .view(row, rows, col, cols)
        .then((next) => {
          if (!current()) return;
          setView(next);
          setLoaded(asked);
        })
        .catch(fail);
    },
  );

  const cells = createMemo(() => new Map(view().cells.map((c) => [c.row * COLS + c.col, c])));
  const cellAt = (p: Pos): CellDto | undefined => cells().get(p.row * COLS + p.col);

  // Råteksten i den aktive cellen: fra utsnittet, eller hentet for seg når den er rullet ut av det.
  const within = (area: number[] | undefined, { col, row }: Pos) => {
    if (!area) return false;
    const [first, rows, left, cols] = area;
    return row >= first && row < first + rows && col >= left && col < left + cols;
  };
  // Skrivbar avledet signal: følger utsnittet når den aktive cellen ligger i det, og beholder
  // ellers forrige verdi, også en satt for hånd (hentingen under og `sheetEditing`).
  const [known, setKnown] = createSignal<{ name: string; input: string }>((prev) => {
    const active = selection().active;
    if (!within(loaded(), active)) return prev ?? { name: "", input: "" };
    return { name: cellName(active), input: cellAt(active)?.input ?? "" };
  });
  createEffect(
    () => {
      const { col, row } = selection().active;
      if (within(window_(), { col, row })) return undefined;
      revision();
      return { col, row };
    },
    (outside) => {
      if (!outside) return;
      const { col, row } = outside;
      const name = cellName({ col, row });
      sheetApi
        .view(row, 1, col, 1)
        .then((v) => {
          if (name === cellName(selection().active))
            setKnown({ name, input: v.cells[0]?.input ?? "" });
        })
        .catch(fail);
    },
  );
  const inputOf = (p: Pos) => {
    const hit = known();
    return hit.name === cellName(p) ? hit.input : (cellAt(p)?.input ?? "");
  };

  // Plassering og rulling.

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
    const { body } = dom;
    const left = offsets()[p.col];
    const right = offsets()[p.col + 1];
    const top = p.row * ROW_H;
    if (left < body.scrollLeft) body.scrollLeft = left;
    else if (right > body.scrollLeft + body.clientWidth) body.scrollLeft = right - body.clientWidth;
    if (top < body.scrollTop) body.scrollTop = top;
    else if (top + ROW_H > body.scrollTop + body.clientHeight)
      body.scrollTop = top + ROW_H - body.clientHeight;
  }

  /** Cellen under pekeren. */
  function positionOf(event: MouseEvent): Pos {
    const rect = dom.content.getBoundingClientRect();
    return {
      col: columnAt(Math.max(0, event.clientX - rect.left)),
      row: clamp(Math.floor((event.clientY - rect.top) / ROW_H), ROWS - 1),
    };
  }

  function scrolled() {
    scrollMemory.left = dom.body.scrollLeft;
    scrollMemory.top = dom.body.scrollTop;
    setScroll({ ...scrollMemory });
  }

  onSettled(() => {
    const { body } = dom;
    body.scrollLeft = scrollMemory.left;
    body.scrollTop = scrollMemory.top;
    const observer = new ResizeObserver(() =>
      setSize({ width: body.clientWidth, height: body.clientHeight }),
    );
    observer.observe(body);
    return () => observer.disconnect();
  });

  return {
    view,
    scroll,
    scrolled,
    resizing,
    setResizing,
    widthOf,
    offsets,
    rowList,
    colList,
    cellAt,
    inputOf,
    setKnown,
    area,
    box,
    reveal,
    positionOf,
    /** Siste brukte kolonne og rad. */
    lastCol: () => Math.max(0, view().usedCols - 1),
    lastRow: () => Math.max(0, view().usedRows - 1),
  };
}
