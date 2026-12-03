// Dokumentkommandoene: nytt, åpne og lagre, med spørsmål om ulagrede endringer.
import { createSignal } from "solid-js";
import { api } from "./api";
import { t } from "./i18n";
import { setTool } from "./layout";
import { documentState, fail, pauseAll, refresh, setNotice } from "./state";

/** Handlingen som venter på at brukeren tar stilling til ulagrede endringer. */
export const [waiting, setWaiting] = createSignal<() => Promise<void>>();

export async function save(saveAs = false): Promise<boolean> {
  try {
    const { done } = await api.save(saveAs);
    await refresh();
    return done;
  } catch (reason) {
    setNotice(t("save.failed", { reason: String(reason) }));
    return false;
  }
}

/** Kjør `action` nå, eller etter spørsmålet hvis noe ville gått tapt. */
function replacing(action: () => Promise<unknown>) {
  const run = async () => {
    pauseAll();
    try {
      await action();
      setTool("move");
    } catch (reason) {
      setNotice(t("open.failed", { reason: String(reason) }));
    }
    await refresh();
  };
  if (documentState().dirty) setWaiting(() => run);
  else void run();
}

export const newDocument = () => replacing(api.newDocument);
export const openDocument = (path: string | null = null) => replacing(() => api.open(path));

/** Menyvalg og hurtigtaster. */
export function fileCommand(id: string) {
  if (id === "new") newDocument();
  else if (id === "open") openDocument();
  else if (id === "save") void save();
  else if (id === "saveAs") void save(true);
}

export const recentFiles = () => api.recentFiles().catch((reason) => (fail(reason), []));
