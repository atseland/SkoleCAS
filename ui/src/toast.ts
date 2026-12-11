// Meldingene til brukeren. De vises over innholdet uten å flytte det. Beskjeder forsvinner av seg
// selv, men ikke når de har en knapp; feil som må tas stilling til (`warnUser`), blir stående til de
// lukkes.
//
// Teksten gis som en funksjon og lages når den vises, så en melding som står framme, følger med
// når språket byttes.
import { createSignal } from "solid-js";
import { onNewDocument, onSurfaceChange } from "./documentScope";
import type { Wording } from "./wording";

export interface Toast {
  text: Wording;
  kind: "info" | "error";
  /** Knappen i beskjeden, f.eks. «Angre». */
  action?: { label: Wording; run: () => void };
  /** Beskjeden trekkes når dette ikke lenger er sant. */
  valid?: () => boolean;
}

/** Flest feil som står samtidig; da går den eldste ut. */
const MOST_NOTICES = 4;

const [notices, setNotices] = createSignal<Wording[]>([]);
export { notices };

/** Vis en feil til den lukkes. Flere står under hverandre; den samme vises bare én gang. */
export const warnUser = (text: Wording) =>
  setNotices((all) =>
    all.some((n) => n() === text()) ? all : [...all, text].slice(-MOST_NOTICES),
  );

export const dismissNotice = (text: Wording) => setNotices((all) => all.filter((n) => n !== text));

export const [toast, setToast] = createSignal<Toast>();

/** Vis en beskjed. En ny avløser den forrige. */
export const inform = (
  text: Wording,
  kind: Toast["kind"] = "info",
  offer: Pick<Toast, "action" | "valid"> = {},
) => setToast({ text, kind, ...offer });

// En knapp som angrer noe i forrige dokument, skal ikke bli stående.
onNewDocument(() => toast()?.action && setToast(undefined));
// Det samme for en knapp som angrer noe på den andre flaten: angrelogg og revisjon er per flate.
onSurfaceChange(() => toast()?.action && setToast(undefined));

/** Hvor lenge beskjeden står, i millisekunder: lengre tekst får lengre tid. En beskjed med knapp
 *  («Angre») står til den lukkes, avløses eller trekkes (`undefined`; brukerens valg 2026-12-11). */
export const duration = (shown: Toast): number | undefined =>
  shown.action
    ? undefined
    : Math.min(15_000, (shown.kind === "error" ? 7000 : 4000) + 60 * shown.text().length);
