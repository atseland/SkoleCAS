// Meldingene til brukeren. De vises over innholdet uten å flytte det. Beskjeder forsvinner av seg
// selv; feil som må tas stilling til (`warnUser`), blir stående til de lukkes.
import { createSignal } from "solid-js";
import { onNewDocument } from "./documentScope";

export interface Toast {
  text: string;
  kind: "info" | "error";
  // --- flyt ---
  /** Knappen i beskjeden, f.eks. «Angre». */
  action?: { label: string; run: () => void };
  /** Beskjeden trekkes når dette ikke lenger er sant. */
  valid?: () => boolean;
}

/** Flest feil som står samtidig; da går den eldste ut. */
const MOST_NOTICES = 4;

const [notices, setNotices] = createSignal<string[]>([]);
export { notices };

/** Vis en feil til den lukkes. Flere står under hverandre; den samme vises bare én gang. */
export const warnUser = (text: string) =>
  setNotices((all) => (all.includes(text) ? all : [...all, text].slice(-MOST_NOTICES)));

export const dismissNotice = (text: string) => setNotices((all) => all.filter((n) => n !== text));

export const [toast, setToast] = createSignal<Toast>();

/** Vis en beskjed. En ny avløser den forrige. */
export const inform = (
  text: string,
  kind: Toast["kind"] = "info",
  offer: Pick<Toast, "action" | "valid"> = {},
) => setToast({ text, kind, ...offer });

// En knapp som angrer noe i forrige dokument, skal ikke bli stående.
onNewDocument(() => toast()?.action && setToast(undefined));

/** Hvor lenge beskjeden står, i millisekunder: lengre tekst får lengre tid. */
export const duration = (shown: Toast) =>
  Math.min(15_000, (shown.kind === "error" ? 7000 : 4000) + 60 * shown.text.length) +
  // Med en knapp skal det være tid til å nå den.
  (shown.action ? 6000 : 0);
