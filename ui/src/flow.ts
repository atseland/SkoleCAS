// Flyten i grensesnittet: beskjeder med «Angre», og de motorkommandoene den trenger
// (crates/skolecas-api/src/flow.rs og clipboard.rs).
import { t } from "./i18n";
import type { SheetReply } from "./sheet";
import { change, documentState, pauseAll } from "./state";
import "./styles/flow.css";
import { inform } from "./toast";
import { call } from "./transport";

export interface DeleteReport {
  name: string;
  /** Objektene som forsvant fordi de bygde på det slettede. */
  dependents: string[];
  revision: number;
}

export const flowApi = {
  /** Ta et øyeblikksbilde av området; gir teksten til utklippstavlen. */
  sheetClip: (range: string, cut: boolean) => call<string>("sheet_clip", { range, cut }),
  /** Lim inn: fra øyeblikksbildet når teksten er den som ble kopiert her. */
  sheetPasteClip: (destination: string, text: string) =>
    call<SheetReply>("sheet_paste_clip", { destination, text }),
  deleteReporting: (id: number) => call<DeleteReport | null>("delete_reporting", { id }),
  /** Angre, men bare hvis innholdet fortsatt har nummeret `revision`. */
  undoAt: (revision: number) => call<boolean>("undo_at", { revision }),
  nudgePoint: (id: number, delta: [number, number, number], unitsPerPx: number) =>
    call<boolean>("nudge_point", { id, delta, unitsPerPx }),
  statsColumns: (range: string) => call<number[]>("stats_columns", { range }),
};

/**
 * Si fra om et steg i dokumentet, med «Angre». `revision` er innholdsnummeret etter steget; har
 * noe annet skjedd siden, ville knappen tatt feil steg, så beskjeden trekkes.
 */
export function informStep(text: string, revision = documentState().revision) {
  inform(text, "info", {
    action: {
      label: t("flow.undo"),
      run: () => {
        pauseAll();
        void change(flowApi.undoAt(revision));
      },
    },
    valid: () => documentState().revision === revision,
  });
}
