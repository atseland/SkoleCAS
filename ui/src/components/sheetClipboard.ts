// Regnearkets utklipp: det som er merket hentes på forhånd, så kopiering kan svare med en gang,
// og innliming går gjennom motoren.
import { createEffect, untrack } from "solid-js";
import { allowPaste, copiedInside } from "../exam";
import { flowApi } from "../flow";
import { t } from "../i18n";
import {
  bounds,
  edit,
  inOrder,
  rangeName,
  selection,
  setSelection,
  setSheetProblem,
  settled,
  sheetApi,
  type Pos,
} from "../sheet";
import { calmRevision, fail, revision } from "../state";

/** Største merking som hentes på forhånd til utklippstavlen. */
const PREFETCH = 20_000;

const normalize = (text: string) => text.replace(/\r\n?/g, "\n").replace(/\n$/, "");

/** `moved` flytter en celle et antall kolonner og rader, innenfor arket. */
export function sheetClipboard(moved: (from: Pos, columns: number, rows: number) => Pos) {
  let prefetched: { range: string; at: number; values: string; inputs: string } | undefined;
  createEffect(() => {
    const range = rangeName(selection());
    const b = bounds(selection());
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

  return { copy, paste, pasteFromClipboard };
}
