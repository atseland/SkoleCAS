// Forbigående beskjeder. De vises over innholdet uten å flytte det, og forsvinner av seg selv.
// Feil som må tas stilling til, går gjennom `setNotice` og blir stående til de lukkes.
import { createSignal } from "solid-js";

export interface Toast {
  text: string;
  kind: "info" | "error";
}

export const [toast, setToast] = createSignal<Toast>();

/** Vis en beskjed. En ny avløser den forrige. */
export const inform = (text: string, kind: Toast["kind"] = "info") => setToast({ text, kind });

/** Hvor lenge beskjeden står, i millisekunder: lengre tekst får lengre tid. */
export const duration = (shown: Toast) =>
  Math.min(15_000, (shown.kind === "error" ? 7000 : 4000) + 60 * shown.text.length);
