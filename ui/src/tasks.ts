// Oppgavene i dokumentet (fanene under toppfeltet). Hver oppgave er det et dokument var før:
// egne flater, CAS-logg, regneark, Python og angring. Motoren eier listen (crates/skolecas-api/src/tasks.rs).
//
// Å velge en annen oppgave gir motoren et nytt dokumentnummer, så grensesnittet nullstiller det
// som hører til dokumentet og bygger arbeidsflaten på nytt, slik som ved «Åpne».
import { flushEdits } from "./documentScope";
import type { TaskList } from "./generated/dto";
import { t } from "./i18n";
import { setTool } from "./layout";
import { flushView, holdView, loadView } from "./prefs";
import { pauseAll, refresh, setTaskList, taskList } from "./state";
import { inform, warnUser } from "./toast";
import { call, logError } from "./transport";

const taskApi = {
  select: (id: number) => call<TaskList>("task_select", { id }),
  add: () => call<TaskList>("task_add", {}),
  rename: (id: number, name: string) => call<TaskList>("task_rename", { id, name }),
  remove: (id: number) => call<TaskList>("task_delete", { id }),
  restore: () => call<TaskList>("task_restore", {}),
};

/** Feilen fra motoren, på valgt språk. */
const refused = (reason: unknown) => {
  logError(reason);
  warnUser(() => String(reason));
};

/**
 * Kjør `action`, som kan bytte oppgaven som vises. Det halvskrevne sendes først; avvises det (f.eks.
 * et Python-program over grensen), byttes det ikke, for da ville utkastet gått tapt.
 */
async function switching(action: () => Promise<TaskList>): Promise<boolean> {
  try {
    await flushEdits();
    await flushView();
  } catch (reason) {
    refused(reason);
    return false;
  }
  pauseAll();
  holdView();
  let done = true;
  try {
    setTaskList(await action());
    setTool("move");
  } catch (reason) {
    refused(reason);
    done = false;
  }
  await loadView();
  await refresh();
  return done;
}

export function selectTask(id: number) {
  if (id === taskList().active) return;
  void switching(() => taskApi.select(id));
}

export const addTask = () => void switching(taskApi.add);

export async function renameTask(id: number, name: string) {
  try {
    setTaskList(await taskApi.rename(id, name));
  } catch (reason) {
    refused(reason);
  }
  await refresh();
}

/** Slett oppgaven. Spørsmålet før, når den har innhold, stilles av fanene. */
export async function deleteTask(id: number) {
  const name = taskList().tasks.find((task) => task.id === id)?.name ?? "";
  if (!(await switching(() => taskApi.remove(id)))) return;
  // Etter byttet, så beskjeden ikke forsvinner med det forrige dokumentet.
  inform(() => t("tasks.deleted", { name }), "info", {
    action: { label: () => t("tasks.undoDelete"), run: () => void switching(taskApi.restore) },
    valid: () => taskList().restorable === name,
  });
}
