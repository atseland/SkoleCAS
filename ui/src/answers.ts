// Besvarelsen (docs/besvarelse.md, B9 fase 3): elevens svar per deloppgave, ●/○ per rad og
// utsnittet til figurene. Motoren eier alt (crates/skolecas-api/src/answers.rs); her ligger bare
// utkastene som ikke er sendt ennå.
//
// Å miste elevens svartekst er den verste feilen i denne funksjonen. Et utkast sendes litt etter at
// eleven skrev, og alltid før oppgavebytte, sletting, lagring, åpning og lukking
// (`onPendingEdits`). Avviser motoren det, står utkastet igjen i feltet, og byttet stopper.
import { createSignal } from "solid-js";
import { leavingDocument, onNewDocument, onPendingEdits } from "./documentScope";
import type { AnswerView, Bounds, Figure, SurfaceKind, TaskList } from "./generated/dto";
import { checkBeforeClosing } from "./python/store";
import { change, refresh, setTaskList, taskList } from "./state";
import { call, EngineFailure } from "./transport";

/** Figuren i panelet, i CSS-piksler (som i skissen). */
export const FIGURE_W = 132;
export const FIGURE_H = 104;

/**
 * Lesingen ble sendt fra oppgaven som var valgt før et bytte, og motoren avviste den
 * (`rpc::check_task`). Panelet bygges på nytt for den nye oppgaven og henter igjen, så det er ingen
 * feil å melde.
 */
export const outdated = (reason: unknown) =>
  reason instanceof EngineFailure && reason.error.code === "task.notActive";

/** Hvor lenge feltet venter etter siste tastetrykk før svaret sendes. */
const SEND_MS = 400;

/** Med `task` gjelder kallet den oppgaven; motoren avviser det når en annen er valgt. */
export const answerApi = {
  view: () => call<AnswerView>("answer_view"),
  /** `bounds` mens eleven justerer; `fitted` viser det tilpassede selv om et valgt er lagret. */
  figure: (
    letter: string | null,
    widthPx: number,
    heightPx: number,
    bounds: Bounds | null = null,
    fitted = false,
    task?: number,
  ) =>
    call<Figure>("answer_figure", {
      letter,
      widthPx,
      heightPx,
      bounds,
      fitted,
      ...(task ? { task } : {}),
    }),
  setFigure: (letter: string | null, bounds: Bounds | null, task?: number) =>
    call<Record<string, never>>("answer_set_figure", { letter, bounds, ...(task ? { task } : {}) }),
};

interface Draft {
  task: number;
  letter: string;
  text: string;
  timer?: ReturnType<typeof setTimeout>;
  /** Sendingen som pågår. */
  sending?: Promise<void>;
  /** Motoren avviste sist (f.eks. for langt); utkastet står til eleven endrer det. */
  failed?: unknown;
}

const key = (task: number, letter: string) => `${task}:${letter}`;

/** Utkastene som ikke er bekreftet av motoren, per oppgave og bokstav. */
const drafts = new Map<string, Draft>();
/** Økes når et utkast endres, så feltene viser det nye. */
const [version, setVersion] = createSignal(0);
const touched = () => setVersion((n) => n + 1);

/** Utkastet til `letter` i oppgaven som vises, hvis det finnes et som ikke er bekreftet. */
export function draftOf(letter: string): string | undefined {
  version();
  return drafts.get(key(taskList().active, letter))?.text;
}

/** Feilen motoren ga på utkastet til `letter`, hvis det ble avvist. */
export function failureOf(letter: string): unknown {
  version();
  return drafts.get(key(taskList().active, letter))?.failed;
}

/** Svarene som er bekreftet av motoren etter at besvarelsen sist ble hentet. Feltet viser dem til
 * neste henting, så det ikke hopper tilbake til den gamle teksten et øyeblikk. */
const confirmed = new Map<string, string>();
/** Økes for hvert bekreftet svar; en henting som startet før, er eldre enn svaret. */
let confirmations = 0;
export const confirmationCount = () => confirmations;

/** Svaret slik motoren har det nå: det bekreftede, ellers `fallback` fra siste henting. */
export function confirmedOr(letter: string, fallback: string): string {
  version();
  return confirmed.get(key(taskList().active, letter)) ?? fallback;
}

/** En ny henting av besvarelsen er vist; de bekreftede svarene står der nå. */
export const viewArrived = () => confirmed.clear();

/** Hvor mange ganger hvert felt er skrevet i; et tilbud om å angre en sletting gjelder til neste. */
const writes = new Map<string, number>();
const writesTo = (id: string) => writes.get(id) ?? 0;

/**
 * Eleven har skrevet `text` i svarfeltet til `letter`. Sendes litt senere. Under et bytte stenges
 * feltet (`leavingDocument`); kommer noe likevel, tas det ikke imot, for det ville gått tapt.
 */
export function writeAnswer(letter: string, text: string): boolean {
  if (leavingDocument()) return false;
  checkBeforeClosing();
  const task = taskList().active;
  const id = key(task, letter);
  writes.set(id, writesTo(id) + 1);
  const draft = drafts.get(id) ?? { task, letter, text };
  draft.text = text;
  draft.failed = undefined;
  clearTimeout(draft.timer);
  draft.timer = setTimeout(() => void send(id).catch(() => undefined), SEND_MS);
  drafts.set(id, draft);
  touched();
  return true;
}

/** Send utkastet `id` nå. Feiler med motorens melding når det avvises; da står det igjen. */
async function send(id: string): Promise<void> {
  const draft = drafts.get(id);
  if (!draft) return;
  clearTimeout(draft.timer);
  draft.timer = undefined;
  // Én sending om gangen per felt; skrev eleven videre mens den pågikk, sendes det nye etterpå.
  if (draft.sending) await draft.sending.catch(() => undefined);
  const current = drafts.get(id);
  if (current !== draft) return;
  const text = draft.text;
  const sending = (async () => {
    // Oppgaven festes i kallet: er en annen valgt når det kommer fram, avviser motoren det heller
    // enn å skrive svaret i feil oppgave.
    const list = await call<TaskList>("answer_set", {
      letter: draft.letter,
      text,
      task: draft.task,
    });
    setTaskList(list);
  })();
  draft.sending = sending;
  try {
    await sending;
  } catch (reason) {
    if (draft.text === text) draft.failed = reason;
    touched();
    throw reason;
  } finally {
    draft.sending = undefined;
  }
  confirmed.set(id, text);
  confirmations++;
  // Skrev eleven videre underveis, står det nyere utkastet og sendes for seg.
  // oxlint-disable-next-line typescript/no-unnecessary-condition -- `draft.timer` kan være satt på nytt under `await`
  if (draft.text === text && !draft.timer) drafts.delete(id);
  touched();
  // Dokumentet er blitt ulagret; vis det i topplinjen.
  void refresh();
}

/** Send alle utkastene nå og vent til motoren har dem. Feiler hvis et avvises. */
export async function flushAnswers(): Promise<void> {
  const results = await Promise.allSettled([...drafts.keys()].map(send));
  const refused = results.find((r): r is PromiseRejectedResult => r.status === "rejected");
  if (refused) throw refused.reason;
}

/**
 * Slett svaret til `letter` (et svar uten merke). Gir, når det er slettet, en sjekk på om angring
 * fortsatt gjelder: bare til noe nytt er skrevet for bokstaven, ellers ville angringen skrevet over
 * det nye.
 */
export async function deleteAnswer(
  letter: string,
  text: string,
): Promise<(() => boolean) | undefined> {
  if (!writeAnswer(letter, "")) return undefined;
  const id = key(taskList().active, letter);
  try {
    await send(id);
  } catch {
    // Utkastet (tom tekst) står; skriv tilbake det eleven hadde, så ingenting går tapt.
    writeAnswer(letter, text);
    return undefined;
  }
  const after = writesTo(id);
  return () => {
    version();
    return writesTo(id) === after && id === key(taskList().active, letter);
  };
}

/** Ta rad `row` med i besvarelsen (●) eller ut av den (○). Ett angresteg på radens flate. */
export const include = (surface: SurfaceKind, row: number, input: string, included: boolean) =>
  change(call("cas_include", { row, input, included, surface }));

// Lagring, åpning, oppgavebytte og lukking venter på svarene; et nytt dokument starter uten utkast.
// Utkastene sendes før dokumentet byttes (`flushEdits`), og et bytte stopper hvis de avvises.
onPendingEdits(flushAnswers);
onNewDocument(() => {
  // Her er utkastene alt sendt: et bytte stopper når de avvises, og feltene tar ikke imot tekst
  // mens det pågår (`whileLeaving`). Det som står igjen, er bekreftet.
  for (const draft of drafts.values()) clearTimeout(draft.timer);
  drafts.clear();
  confirmed.clear();
  writes.clear();
  touched();
});
