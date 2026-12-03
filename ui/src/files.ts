// Dokumentkommandoene: nytt, åpne og lagre, med spørsmål om ulagrede endringer.
import { createSignal } from "solid-js";
import { api } from "./api";
import { showAppNotices } from "./appdata";
import { dialogCommand } from "./commands";
import { flushEdits } from "./documentScope";
import { examActive } from "./exam";
import { t } from "./i18n";
import { setTool } from "./layout";
import { flushView, holdView, loadView } from "./prefs";
import { documentState, fail, pauseAll, refresh } from "./state";
import { warnUser } from "./toast";
import { logError } from "./transport";
import { inform } from "./toast";

/** Handlingen som venter på at brukeren tar stilling til ulagrede endringer. */
export const [waiting, setWaiting] = createSignal<() => Promise<void>>();

export async function save(saveAs = false): Promise<boolean> {
  try {
    await flushView();
    const { done } = await api.save(saveAs);
    await refresh();
    // --- layout-ux --- Kvittering: filnavnet øverst er lett å overse.
    if (done) inform(t("filemenu.saved", { name: documentState().name ?? "" }));
    return done;
  } catch (reason) {
    logError(reason);
    warnUser(t("save.failed", { reason: String(reason) }));
    return false;
  }
}

/** Kjør `action` nå, eller etter spørsmålet hvis noe ville gått tapt. */
export function replacing(action: () => Promise<unknown>) {
  const run = async () => {
    // --- flyt --- Hvor markøren stod, før arbeidsflaten eventuelt bygges på nytt.
    const working = document.activeElement?.closest(".content") != null;
    pauseAll();
    holdView();
    try {
      await action();
      setTool("move");
    } catch (reason) {
      logError(reason);
    warnUser(t("open.failed", { reason: String(reason) }));
    }
    await loadView();
    await refresh();
    // --- flyt ---
    if (working && document.activeElement === document.body) {
      document.querySelector<HTMLElement>(".content :is(input[data-complete], .sheet-editor, canvas)")?.focus();
    }
    // --- filer ---
    await showAppNotices();
  };
  // --- flyt --- Det halvskrevne sendes først, så spørsmålet om lagring gjelder det også.
  void flushEdits()
    .then(refresh)
    .then(async () => {
      if (documentState().dirty) setWaiting(() => run);
      else await run();
    });
}

export const newDocument = () => replacing(api.newDocument);
export const openDocument = (path: string | null = null) => {
  if (examActive()) inform(t("exam.noOpen"));
  else replacing(() => api.open(path));
};

/** Menyvalg og hurtigtaster. */
export function fileCommand(id: string) {
  if (dialogCommand(id)) return;
  if (id === "new") newDocument();
  else if (id === "open") openDocument();
  else if (id === "save") void save();
  else if (id === "saveAs") void save(true);
}

export const recentFiles = () => api.recentFiles().catch((reason) => (fail(reason), []));
