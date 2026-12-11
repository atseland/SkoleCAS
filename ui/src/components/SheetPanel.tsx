// Regnearket: et rutenett som bare tegner cellene i utsnittet. Alt innhold ligger i Rust.
//
// Ett inntastingsfelt ligger over den aktive cellen. Det har fokus hele tiden, er usynlig til man
// begynner å skrive, og tar imot taster og utklippstavle.
//
// Her står verktøylinjen, formellinjen og kommandoene. Utsnittet (`sheetViewport`), redigeringen
// (`sheetEditing`), tastene (`sheetKeyboard`), pekeren (`sheetPointer`) og rutenettet (`SheetGrid`)
// har hver sin modul.
import type { EngineError } from "../api";
import { createEffect, createSignal, onSettled, Show } from "solid-js";
import { documentEpoch } from "../documentScope";
import { flowApi } from "../flow";
import { errorText, t } from "../i18n";
import {
  cellName,
  edit,
  rangeName,
  selection,
  setSelection,
  setSheetProblem,
  setStatsRequest,
  settled,
  sheetApi,
  sheetProblem,
  commaRange,
  setCommaRange,
  statsRequest,
  type StatsRequest,
} from "../sheet";
import { change, fail, revision } from "../state";
import "../styles/sheet.css";
import ContextMenu, { type MenuItem } from "./ContextMenu";
import SheetStatsDialog from "./SheetStatsDialog";
import SheetGrid from "./SheetGrid";
import { leftWithWindow } from "../windowFocus";
import { sheetClipboard } from "./sheetClipboard";
import { sheetEditing } from "./sheetEditing";
import { sheetKeyboard } from "./sheetKeyboard";
import { sheetPointer } from "./sheetPointer";
import { moved, ROW_H, sheetViewport, type SheetDom } from "./sheetViewport";
import { ariaBool } from "../aria";
import { reasonText } from "../transport";

const ICON = {
  import: "M12 4v11M7 10l5 5 5-5M5 20h14",
  export: "M12 15V4M7 9l5-5 5 5M5 20h14",
  stats: "M4 20V10M10 20V4M16 20v-7M21 20H3",
};
const Glyph = (props: { d: string }) => (
  <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
    <path d={props.d} />
  </svg>
);

export default function SheetPanel() {
  // Fylles av `ref` når elementene lages.
  const dom = {} as SheetDom;
  const view = sheetViewport(dom);
  const cell = sheetEditing(view, dom);
  const clipboard = sheetClipboard(moved);
  const [menu, setMenu] = createSignal<{ x: number; y: number }>();
  const [address, setAddress] = createSignal<string>();
  const pointer = sheetPointer(view, cell, dom, () => setMenu(undefined));

  // Kommandoer.

  function structure(rows: boolean, remove: boolean) {
    const b = view.area();
    const at = rows ? b.top : b.left;
    const count = rows ? b.bottom - b.top + 1 : b.right - b.left + 1;
    void edit(() => sheetApi.structure(rows, remove, at, count));
  }

  async function makeList(points: boolean) {
    const range = rangeName(selection());
    await settled();
    const result = await change(sheetApi.makeList(range, points));
    if (result?.status === "error") setSheetProblem(() => errorText(result));
    else setSheetProblem();
  }

  async function statistics() {
    const range = rangeName(selection());
    const b = view.area();
    const born = documentEpoch();
    await settled();
    const request = await suggested(range, b);
    if (born === documentEpoch()) setStatsRequest(request);
  }

  // To tallkolonner er x og y, ikke ett datasett.
  async function suggested(range: string, area: StatsRequest["area"]): Promise<StatsRequest> {
    const mode = "one" as const;
    const width = area.right - area.left + 1;
    if (width < 2) return { range, area, mode };
    try {
      const numeric = await flowApi.statsColumns(range);
      if (width === 2 && numeric.length === 2) return { range, area, mode: "two" };
      if (numeric.length === 1) {
        const { top, bottom } = area;
        const col = numeric[0];
        const part = rangeName({ active: { col, row: top }, end: { col, row: bottom } });
        return { range, area, mode, part };
      }
    } catch (reason) {
      fail(reason);
    }
    return { range, area, mode };
  }

  async function fileCommand(command: "import" | "export") {
    await settled();
    const { active } = selection();
    let notice: EngineError | null | undefined;
    setCommaRange(undefined);
    try {
      if (command === "import") notice = (await sheetApi.importCsv(cellName(active))).notice;
      else await sheetApi.exportCsv();
      const found = notice;
      setSheetProblem(found ? () => errorText(found) : undefined);
    } catch (reason) {
      setSheetProblem(() => t("sheet.csvFailed", { reason: reasonText(reason) }));
    }
    await change(Promise.resolve());
    if (!notice) return;
    // Det som ble lest inn, ligger nedenfor og til høyre for cellen det ble satt inn i.
    const end = {
      col: Math.max(active.col, view.lastCol()),
      row: Math.max(active.row, view.lastRow()),
    };
    setCommaRange(rangeName({ active, end }));
  }

  function toggleBold() {
    const range = rangeName(selection());
    const bold = !view.cellAt(selection().active)?.bold;
    void edit(() => sheetApi.bold(range, bold));
  }

  const twoColumns = () => view.area().right - view.area().left === 1;

  function menuItems(): MenuItem[] {
    const items: (MenuItem | false)[] = [
      { label: t("sheet.cut"), run: () => clipboard.copy(true) },
      { label: t("sheet.copy"), run: () => clipboard.copy(false) },
      { label: t("sheet.paste"), run: () => void clipboard.pasteFromClipboard() },
      { label: t("sheet.clear"), run: cell.clearSelection },
      { label: t("sheet.insertRow"), run: () => structure(true, false) },
      { label: t("sheet.deleteRow"), run: () => structure(true, true) },
      { label: t("sheet.insertColumn"), run: () => structure(false, false) },
      { label: t("sheet.deleteColumn"), run: () => structure(false, true) },
      { label: t("sheet.bold"), run: toggleBold },
      { label: t("sheet.makeList"), run: () => void makeList(false) },
      twoColumns() && { label: t("sheet.makePoints"), run: () => void makeList(true) },
      { label: t("sheet.analysis"), run: () => void statistics() },
    ];
    return items.filter((i): i is MenuItem => i !== false);
  }

  function menuAtActive() {
    const p = selection().active;
    view.reveal(p);
    const rect = dom.content.getBoundingClientRect();
    setMenu({ x: rect.left + view.offsets()[p.col] + 16, y: rect.top + (p.row + 1) * ROW_H });
  }

  const { keys, editorKeys } = sheetKeyboard(view, cell, dom, {
    toggleBold,
    openMenu: menuAtActive,
  });

  // Navneboksen.

  async function goTo(event: KeyboardEvent) {
    if (event.key === "Escape") {
      setAddress(undefined);
      return cell.focus();
    }
    if (event.key !== "Enter") return;
    event.preventDefault();
    const typed = address() ?? "";
    setAddress(undefined);
    const born = documentEpoch();
    const next = await sheetApi.address(typed).catch((reason) => (fail(reason), null));
    if (!next || born !== documentEpoch()) return;
    setSelection(next);
    view.reveal(next.active);
    cell.focus();
  }

  // Oppryddingen fra `onSettled` kjører før panelets egne `onCleanup`, som i 1.x.
  onSettled(() => () => {
    cell.commit();
    setStatsRequest(undefined);
  });

  // Menyen gjaldt innholdet slik det var.
  createEffect(
    revision,
    () => {
      setMenu(undefined);
    },
    { defer: true },
  );

  return (
    <div class="panel-body sheet">
      <div class="verktoyrad sheet-tools" role="toolbar" aria-label={t("sheet.toolbar")}>
        <button type="button" class="tekstknapp kant" onClick={() => void fileCommand("import")}>
          <Glyph d={ICON.import} />
          {t("sheet.import")}
        </button>
        <button type="button" class="tekstknapp kant" onClick={() => void fileCommand("export")}>
          <Glyph d={ICON.export} />
          {t("sheet.export")}
        </button>
        <button
          type="button"
          class="tekstknapp kant"
          aria-pressed={ariaBool(statsRequest() !== undefined)}
          onClick={() => void statistics()}
        >
          <Glyph d={ICON.stats} />
          {t("sheet.analysisOpen")}
        </button>
      </div>
      <div class="sheet-bar">
        <input
          type="text"
          class="felt liten-felt sheet-address"
          aria-label={t("sheet.address")}
          value={address() ?? rangeName(selection())}
          onInput={(e) => setAddress(e.currentTarget.value)}
          onKeyDown={(event) => void goTo(event).catch(fail)}
          onBlur={(event) => !leftWithWindow(event) && setAddress(undefined)}
          spellcheck="false"
          autocomplete="off"
        />
        <input
          ref={dom.bar}
          type="text"
          data-complete="sheet"
          role="combobox"
          aria-autocomplete="list"
          aria-expanded="false"
          aria-controls="completions"
          class="felt liten-felt sheet-formula"
          aria-label={t("sheet.formula")}
          value={cell.editing()?.text ?? view.inputOf(selection().active)}
          onFocus={() => {
            const e = cell.editing();
            if (e) cell.setEditing({ ...e, mode: "bar" });
            else cell.begin("bar");
          }}
          onInput={(e) => cell.setText(e.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.isComposing) return;
            const current = cell.editing();
            if (current) editorKeys(event, current);
          }}
          onBlur={(event) =>
            !leftWithWindow(event) && event.relatedTarget !== dom.sink && cell.commit()
          }
          spellcheck="false"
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
      <SheetGrid
        dom={dom}
        view={view}
        cell={cell}
        pointer={pointer}
        clipboard={clipboard}
        onKeyDown={keys}
        onMenu={setMenu}
      />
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
        {(request) => (
          <SheetStatsDialog request={request} onClose={() => setStatsRequest(undefined)} />
        )}
      </Show>
    </div>
  );
}
