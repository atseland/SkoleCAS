// Dokumentkommandoene: nytt, åpne og lagre, med spørsmål om ulagrede endringer.
import type { MenuAction } from "./generated/contract";
import { createSignal } from "solid-js";
import { api } from "./api";
import { showAppNotices } from "./appdata";
import { dialogCommand, type AppDialog } from "./commands";
import { flushEdits, settleEdits, whileLeaving } from "./documentScope";
import { examRules } from "./exam";
import { t } from "./i18n";
import { setTool } from "./layout";
import { flushView, holdView, loadView } from "./prefs";
import { documentState, fail, followTasks, holdDrawing, pauseAll, refresh } from "./state";
import { inform, warnUser } from "./toast";
import { logError, reasonText } from "./transport";

/** Handlingen som venter på at brukeren tar stilling til ulagrede endringer. */
export const [waiting, setWaiting] = createSignal<() => Promise<void>>();

export async function save(saveAs = false): Promise<boolean> {
  try {
    // Det eleven nettopp har skrevet (f.eks. i Python-panelet) skal være med i fila.
    await settleEdits();
    await flushView();
    const { done } = await api.save(saveAs);
    await refresh();
    // Kvittering: filnavnet øverst er lett å overse.
    if (done) {
      const name = documentState().name ?? "";
      inform(() => t("filemenu.saved", { name }));
    }
    return done;
  } catch (reason) {
    logError(reason);
    warnUser(() => t("save.failed", { reason: reasonText(reason) }));
    return false;
  }
}

/** Kjør `action` nå, eller etter spørsmålet hvis noe ville gått tapt. */
export function replacing(action: () => Promise<unknown>) {
  const run = () =>
    whileLeaving(async () => {
      // Hvor markøren stod, før arbeidsflaten eventuelt bygges på nytt.
      const working = document.activeElement?.closest(".content") != null;
      pauseAll();
      holdView();
      // Fra byttet sendes: en tegneliste bedt om nå, hadde gått med den gamle oppgavens id (Codex
      // 4b F1). `loadView` slipper grafikken.
      holdDrawing();
      try {
        await action();
        setTool("move");
      } catch (reason) {
        logError(reason);
        warnUser(() => t("open.failed", { reason: reasonText(reason) }));
      }
      await followTasks();
      // Henter også innholdet.
      await loadView();
      if (working && document.activeElement === document.body) {
        document
          .querySelector<HTMLElement>(".content :is(input[data-complete], .sheet-editor, canvas)")
          ?.focus();
      }
      await showAppNotices();
    });
  // Det halvskrevne sendes først, så spørsmålet om lagring gjelder det også. Avvises det (f.eks.
  // Python-filer over grensen), byttes ikke dokumentet: utkastet ville gått tapt. Eleven får feilen
  // og må rette den, eller fjerne det som er for stort, først.
  // Fra sendingen til spørsmålet om lagring (eller byttet) tar ikke besvarelsen imot tekst.
  void whileLeaving(async () => {
    await flushEdits();
    // Bare tilstanden, ikke hele øyeblikksbildet (som regner ut CAS-radene): innholdet hentes etter
    // byttet uansett. Har sendingen endret noe som ikke vises ennå, hentes det, så skjermen er
    // riktig om eleven avbryter spørsmålet om lagring.
    const engine = await api.documentState();
    const shown = documentState();
    const keys = Object.keys(engine) as (keyof typeof engine)[];
    if (keys.some((key) => engine[key] !== shown[key])) await refresh();
    // Kan en endring ha kommet etter at tilstanden ble lest (en lagring som pågikk, svarte
    // `dirty: false`), viser den siste hentingen det: spør da heller én gang for mye (Codex F1).
    return engine.dirty || documentState().dirty;
  })
    .then(async (dirty) => {
      if (dirty) setWaiting(() => run);
      else await run();
    })
    .catch((reason) => {
      logError(reason);
      warnUser(() => t("open.failed", { reason: reasonText(reason) }));
    });
}

export const newDocument = () => replacing(api.newDocument);
export const openDocument = (path: string | null = null) => {
  if (!examRules().readFiles) inform(() => t("exam.noOpen"));
  else replacing(() => api.open(path));
};

/** Menyvalg og hurtigtaster. */
export function fileCommand(id: MenuAction | AppDialog) {
  if (dialogCommand(id)) return;
  if (id === "new") newDocument();
  else if (id === "open") openDocument();
  else if (id === "save") void save();
  else if (id === "saveAs") void save(true);
}

export const recentFiles = () => api.recentFiles().catch((reason) => (fail(reason), []));
