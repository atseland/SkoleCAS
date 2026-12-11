// Oppgavene i dokumentet (fanene under toppfeltet). Hver oppgave er det et dokument var før:
// egne flater, CAS-logg, regneark, Python og angring. Motoren eier listen (crates/skolecas-api/src/tasks.rs).
//
// Å velge en annen oppgave gir motoren et nytt dokumentnummer, så grensesnittet nullstiller det
// som hører til dokumentet og bygger arbeidsflaten på nytt, slik som ved «Åpne».
import { createSignal } from "solid-js";
import { flushEdits, whileLeaving } from "./documentScope";
import type { Task, TaskList } from "./generated/dto";
import { t } from "./i18n";
import { setTool } from "./layout";
import { flushView, holdView, loadView } from "./prefs";
import { holdDrawing, pauseAll, refresh, setTaskList, taskList } from "./state";
import { inform, warnUser } from "./toast";
import { call, logError, reasonText } from "./transport";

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
  warnUser(() => reasonText(reason));
};

const [busy, setBusy] = createSignal(false);
/** Et bytte pågår; arbeidsflaten tar ikke imot noe til det er ferdig (App.tsx). */
export { busy as switchingTask };

// Byttene kjøres ett om gangen, i den rekkefølgen de ble bedt om. En vanlig løftekjede, ikke
// `serial()`: den ville holdt fast oppgaven som var valgt da byttet ble bedt om (`transport.ts`), og
// kallene etter byttet skal gjelde den nye.
let chain: Promise<unknown> = Promise.resolve();
function inTurn<T>(job: () => Promise<T>): Promise<T> {
  const run = chain.then(job);
  chain = run.catch(() => undefined);
  return run;
}

/**
 * Kjør `action`, som kan bytte oppgaven som vises. Det halvskrevne sendes først; avvises det (f.eks.
 * et Python-program over grensen), byttes det ikke, for da ville utkastet gått tapt.
 */
const switching = (action: () => Promise<TaskList>) =>
  inTurn(() => whileLeaving(() => switchNow(action)));

/** Selve byttet; kalles bare når det er dets tur i `inTurn`. */
async function switchNow(action: () => Promise<TaskList>): Promise<boolean> {
  try {
    // Før arbeidsflaten stenges: feltet med fokus sender innholdet sitt når det forlates.
    await flushEdits();
    await flushView();
  } catch (reason) {
    refused(reason);
    return false;
  }
  // Fra nå til den nye oppgaven vises, ville et klikk i arbeidsflaten gått til den gamle visningen.
  setBusy(true);
  try {
    pauseAll();
    holdView();
    // Fra byttet sendes: en tegneliste bedt om nå, hadde gått med den gamle oppgavens id (Codex
    // 4b F1). `loadView` slipper grafikken.
    holdDrawing();
    let done = true;
    try {
      setTaskList(await action());
      setTool("move");
    } catch (reason) {
      refused(reason);
      done = false;
    }
    // Henter også innholdet.
    await loadView();
    return done;
  } finally {
    setBusy(false);
  }
}

/**
 * Oppgaven `id` slik motoren ser den når det halvskrevne er sendt: om den er tom, kan avhenge av et
 * Python-program som ennå ikke er lagret. `undefined` når den ikke finnes, eller sendingen avvises.
 */
export async function settledTask(id: number): Promise<Task | undefined> {
  try {
    await flushEdits();
    const list = await call<TaskList>("task_list", {});
    setTaskList(list);
    return list.tasks.find((task) => task.id === id);
  } catch (reason) {
    refused(reason);
    return undefined;
  }
}

/** Fanen som sist ble valgt; et valg som ikke er kjørt ennå, hoppes over når et nyere kommer. */
let wanted: number | undefined;

export function selectTask(id: number) {
  wanted = id;
  void inTurn(async () => {
    // Om denne er den aktive, avgjøres når det er dens tur: et bytte foran kan ha endret det.
    if (wanted !== id || id === taskList().active) return;
    // Felt utenfor arbeidsflaten og visninger med egen kø stenges før det halvskrevne sendes.
    await whileLeaving(() => switchNow(() => taskApi.select(id)));
  });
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
