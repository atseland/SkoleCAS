// Tilstanden og handlingene i CAS-flaten: utkast, aktiv rad, feil, menyer og utregning. Komponentene
// (CasLog, CasRow, CasComposer, CasNextSteps) leser og kaller bare gjennom `CasCtx`. Alt regnes ut i
// Rust; her styres bare hva som vises og sendes.
import {
  createEffect,
  createRoot,
  createSignal,
  onCleanup,
  untrack,
  type Accessor,
  type Setter,
} from "solid-js";
import { api, type CasMode, type CasRow, type Interpretation, type SurfaceKind } from "../api";
import { itemAt } from "../arrays";
import { documentEpoch, onNewDocument, onSurfaceChange } from "../documentScope";
import { setApp } from "../layout";
import { onSurface } from "../transport";
import { errorText, t, type Key } from "../i18n";
import { insert } from "../keyboard";
import { casRows, change, documentState, fail, taskList } from "../state";
import { inform } from "../toast";
import { informStep } from "../flow";
import { announce, speak } from "../a11y";
import { type MenuItem } from "./ContextMenu";
import { type SourcedFailure } from "./InputError";
import { serial } from "../queue";
import { createSlidersKey } from "../sliders";
import { casRowKeys, casRowMenuItems } from "./CasRowExtras";

/** Knappene som står framme under en rad; resten ligger under «Flere». */
export const PRIMARY: CasMode[] = ["solve", "factor", "integral"];
const MORE: CasMode[] = ["exact", "numeric", "keep", "nSolve", "expand", "derivative"];
/** Knappene som utfører en kommando; Enter på en slik rad beholder den. */
const COMMANDS: CasMode[] = ["solve", "nSolve", "factor", "expand", "derivative", "integral"];

export type RowFailure = SourcedFailure & { row: number };
/** Hvor en meny åpnes, og for hvilken rad. */
export type MenuAt = {
  x: number;
  y: number;
  row: number;
  /** Knappen som åpnet menyen; fokus går dit når menyen lukkes (som for en menyknapp). */
  opener?: HTMLElement;
};

// Uferdige inntastinger overlever bytte av delapp og av oppgave, og står per oppgave og flate: 2D og
// 3D har hver sin logg, og hver oppgave sin, så utkastet til rad 3 i 2D skal ikke dukke opp som rad 3
// i 3D eller i en annen oppgave. Oppgave-id-ene brukes aldri på nytt (`tasks.rs`), så et utkast fra
// et dokument som er byttet ut, kan ikke havne i det nye.
type Drafts = Partial<Record<number, string>>;
const [allDrafts, setAllDrafts] = createSignal<Partial<Record<string, Drafts>>>({});
const draftKey = (task: number, on: SurfaceKind) => `${task}:${on}`;
const draftsOf = (task: number, on: SurfaceKind): Drafts => allDrafts()[draftKey(task, on)] ?? {};
function updateDrafts(
  task: number,
  on: SurfaceKind,
  update: Drafts | ((all: Drafts) => Drafts),
): Drafts {
  const key = draftKey(task, on);
  let next: Drafts = {};
  // Endringen bygger på forrige setters verdi, også når to kommer i samme løp (i Solid 2 gir
  // `allDrafts()` den gamle til oppdateringene er kjørt; funksjonen får den nye).
  setAllDrafts((all) => {
    next = typeof update === "function" ? update(all[key] ?? {}) : update;
    return { ...all, [key]: next };
  });
  return next;
}
// Utkastene til oppgaver som ikke finnes lenger (slettet, eller i et dokument som er byttet ut), glemmes.
createRoot(() =>
  createEffect(
    () => new Set(taskList().tasks.map((task) => String(task.id))),
    (live) => {
      const all = untrack(allDrafts);
      const kept = Object.entries(all).filter(([key]) => live.has(key.split(":")[0]));
      if (kept.length < Object.keys(all).length) setAllDrafts(Object.fromEntries(kept));
    },
  ),
);

/** Der radene ble satt inn eller tatt bort: `at` rader står foran, og `delta` rader kom til (eller gikk). */
type RowShift = { at: number; delta: number };

/** Er det samme rad før og etter? Tallene etter `$` og `#` flyttes når rader settes inn over. */
function sameRow(a: CasRow, b: CasRow): boolean {
  if (a.object !== undefined && b.object !== undefined) return a.object === b.object;
  const plain = (row: CasRow) => row.input.replace(/([$#])\d+/g, "$1");
  return plain(a) === plain(b);
}

/** Hurtigtasten for ny deloppgave, som `aria-keyshortcuts`. */
export const NEW_SUBTASK_SHORTCUT = "Alt+D";

/** Alt+D, matchet på tasten (`KeyD`): ⌥D gir `∂` som `event.key` på Mac (P6). */
export const isNewSubtaskKey = (event: KeyboardEvent) =>
  event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey && event.code === "KeyD";

/** Utregninger fra panelet som pågår; de styrer utkastene selv (`evaluate`, `append`). */
let evaluating = 0;
/** «Flytt til 3D» venter på motoren; et klikk til nå ville flyttet raden som rykket opp. */
let moving = false;

/**
 * Finn ut hvor rader er satt inn eller tatt bort mellom to utlistinger (gliderne som settes inn
 * over raden som spurte, verktøy som lager rader nederst, og angre av dem), også i en tom logg.
 * `undefined` når antallet er det samme, eller når radene ikke lar seg legge oppå hverandre.
 */
export function rowShift(before: CasRow[], after: CasRow[]): RowShift | undefined {
  const delta = after.length - before.length;
  if (delta === 0) return undefined;
  const [short, long] = delta > 0 ? [before, after] : [after, before];
  const size = Math.abs(delta);
  // Fra nederst: en ny rad nederst er den vanlige.
  for (let at = short.length; at >= 0; at--) {
    if (short.every((row, i) => sameRow(row, long[i < at ? i : i + size]))) return { at, delta };
  }
  return undefined;
}

/** Hvor rad `row` står etter flyttingen; `undefined` når raden gikk bort. */
export function movedRow(row: number, { at, delta }: RowShift): number | undefined {
  if (row <= at) return row;
  if (delta > 0) return row + delta;
  return row <= at - delta ? undefined : row + delta;
}

const shiftListeners = new Set<(shift: RowShift) => void>();
/** Radene sist, og oppgaven de hørte til; `undefined` før første utlisting og etter et bytte. */
let listed: { rows: CasRow[]; task: number } | undefined;
// Radene i et annet dokument, på en annen flate eller i en annen oppgave er ikke «før» og «etter»
// for hverandre, så forskjellen regnes ikke ut over byttet.
onNewDocument(() => (listed = undefined));
onSurfaceChange(() => (listed = undefined));
createRoot(() =>
  createEffect(casRows, (rows) => {
    const task = untrack(() => taskList().active);
    const shift = listed?.task === task ? rowShift(listed.rows, rows) : undefined;
    listed = { rows, task };
    if (!shift || evaluating > 0) return;
    // Utkastene følger raden de hører til.
    updateDrafts(taskList().active, documentState().surface, (all) => {
      const next: Drafts = {};
      for (const [key, text] of Object.entries(all)) {
        const moved = movedRow(Number(key), shift);
        if (moved !== undefined) next[moved] = text;
      }
      return next;
    });
    shiftListeners.forEach((listener) => listener(shift));
  }),
);

/** Det CAS-komponentene deler. Lages én gang per `CasPanel`. */
export interface CasCtx {
  /** Lista med radene; `CasLog` setter den. */
  setList: (el: HTMLOListElement) => void;
  drafts: Accessor<Drafts>;
  setDrafts: Setter<Drafts>;
  active: Accessor<number | undefined>;
  setActive: Setter<number | undefined>;
  error: Accessor<RowFailure | undefined>;
  setError: Setter<RowFailure | undefined>;
  substituting: Accessor<number | undefined>;
  setSubstituting: Setter<number | undefined>;
  /** «Flere»-menyen som er åpen. */
  more: Accessor<MenuAt | undefined>;
  setMore: Setter<MenuAt | undefined>;
  /** Menyen for hvordan raden leses (Definisjon/Likning). */
  reading: Accessor<MenuAt | undefined>;
  setReading: Setter<MenuAt | undefined>;

  count: () => number;
  current: () => number;
  composer: () => number;
  composerFailure: () => RowFailure | undefined;
  text: (row: number) => string;
  changed: (row: number) => boolean;
  enterMode: (row: number) => CasMode;
  modeLabel: (mode: CasMode) => string;

  focusRow: (row: number) => void;
  setDraft: (row: number, value: string | undefined) => void;
  run: (row: number, mode: CasMode, advance: boolean) => void;
  next: (from: number, mode: CasMode) => void;
  /** Regn ut `source` i en ny rad nederst; et uferdig utkast i komponisten blir stående. */
  append: (source: string, mode: CasMode) => void;
  /** Legg neste ledige deloppgavemerke (`d)`) til nederst (Alt+D). */
  newSubtask: () => void;
  /** Sett `text` i inntastingen nederst og markøren etter den; står det alt et utkast der, settes den inn ved markøren. */
  fillComposer: (text: string) => void;
  keys: (event: KeyboardEvent, row: number) => void;
  reference: (row: number, copy: boolean) => void;
  remove: (row: number) => Promise<void>;
  show: (row: number, shown: boolean, createSliders?: boolean) => Promise<void>;
  flip: (row: number) => Promise<void>;
  interpret: (row: number, choice: Interpretation | undefined) => Promise<void>;
  /** Sjekk i stedet om det raden sier stemmer: `a = 3` blir `a == 3`. */
  check: (row: number, input: string) => Promise<void>;
  /** Raden hører til 3D (`RowOffer`): flytt den dit og bytt til 3D. */
  moveToSpace: (row: number) => Promise<void>;
  /** Raden hører til en annen flate; regn ut `text` i stedet (`RowOffer`). */
  rewrite: (row: number, text: string) => void;
  substitute: (variable: string, value: string) => void;
  moreItems: (row: number) => MenuItem[];
  readingItems: (row: number) => MenuItem[];
}

export function createCasController(): CasCtx {
  let list: HTMLOListElement | undefined;
  // `ownedWrite`: fokus som settes tilbake når en dialog lukkes (i dens opprydding), velger raden.
  const [active, setActive] = createSignal<number | undefined>(undefined, { ownedWrite: true });
  const [error, setError] = createSignal<RowFailure>();
  const [substituting, setSubstituting] = createSignal<number>();
  const [more, setMore] = createSignal<MenuAt>();
  const [reading, setReading] = createSignal<MenuAt>();
  /** Utregningene kjøres i rekkefølge, så en Enter som kommer tett ikke går tapt. */
  const evaluations = serial();
  /** Operasjoner i køen; radnummeret følger raden når rader settes inn over eller tas bort. */
  const waiting = new Set<{ row: number }>();
  const moveRow = (shift: RowShift) => (row: number) => movedRow(row, shift);
  const listener = (shift: RowShift) => {
    const moved = moveRow(shift);
    for (const op of waiting) op.row = moved(op.row) ?? shift.at + 1;
    setActive((row) => (row === undefined ? row : (moved(row) ?? shift.at + 1)));
    setError((failure) => {
      const row = failure && moved(failure.row);
      return failure && row !== undefined ? { ...failure, row } : undefined;
    });
    const follow = <T extends { row: number }>(at: T | undefined) => {
      const row = at && moved(at.row);
      return at && row !== undefined ? { ...at, row } : undefined;
    };
    setMore(follow);
    setReading(follow);
    setSubstituting((row) => (row === undefined ? row : moved(row)));
  };
  shiftListeners.add(listener);
  onCleanup(() => shiftListeners.delete(listener));

  /** Legg en operasjon på raden i køen; den får radnummeret slik raden står når den kjøres. */
  function queue<T>(row: number, task: (row: () => number) => Promise<T> | T): Promise<T> {
    const op = { row };
    waiting.add(op);
    return evaluations(() => task(() => op.row)).finally(() => waiting.delete(op));
  }

  // Panelet hører til flaten det ble laget på, og et svar som kommer etter et flatebytte, gjelder
  // fortsatt den. Alle kall til motoren sendes derfor med denne flaten (`onHome`), og utkastene
  // panelet rører, er alltid denne flatens. Bare det som styrer visningen (fokus, feilkort,
  // opplesing), krever at flaten fortsatt vises (`onScreen`), for loggen og radene (`casRows`) er da
  // den andre flatens.
  const home = untrack(() => documentState().surface);
  // Arbeidsflaten bygges på nytt for hver oppgave, så panelet hører også til én oppgave. Ved
  // oppstart kan panelet komme før oppgavelisten (id 0); da er det den første som blir valgt.
  const madeIn = untrack(() => taskList().active);
  const homeTask = () => madeIn || untrack(() => taskList().active);
  const onScreen = () => documentState().surface === home;
  const onHome = <T>(work: () => T) => onSurface(home, work);
  const drafts = () => draftsOf(homeTask(), home);
  const setDrafts = ((update: Drafts | ((all: Drafts) => Drafts)) =>
    updateDrafts(homeTask(), home, update)) as Setter<Drafts>;
  const savedInput = (row: number) => (onScreen() ? casRows()[row - 1]?.input : undefined);

  const count = () => casRows().length;
  const current = () => Math.min(active() ?? count() + 1, count() + 1);
  const text = (row: number) => drafts()[row] ?? savedInput(row) ?? "";
  const changed = (row: number) => {
    const draft = drafts()[row];
    return draft !== undefined && draft !== (savedInput(row) ?? "");
  };

  function focusRow(row: number) {
    const at = Math.max(1, Math.min(row, count() + 1));
    setActive(at);
    list?.parentElement?.querySelector<HTMLInputElement>(`[data-cas-row="${at}"]`)?.focus();
  }

  function setDraft(row: number, value: string | undefined) {
    setDrafts((all) => {
      const next = { ...all };
      if (value === undefined) delete next[row];
      else next[row] = value;
      return next;
    });
    if (error()?.row === row) setError(undefined);
  }

  const enterMode = (row: number): CasMode => {
    const own = itemAt(casRows(), row - 1)?.mode;
    return own && COMMANDS.includes(own) ? own : "exact";
  };

  /** `typed`: teksten når den nettopp er satt som utkast (Solid 2 viser utkastet først etter oppdateringen). */
  function run(row: number, mode: CasMode, advance: boolean, typed = text(row)) {
    let source = typed;
    // En knapp på den tomme raden virker på svaret over.
    if (source.trim() === "" && !advance && row > 1 && row === count() + 1) source = `$${row - 1}`;
    if (source.trim() === "") return focusRow(row);
    const born = documentEpoch();
    const composed = row === count() + 1;
    // En utregning som venter i køen, skal ikke havne i et nytt dokument. Et flatebytte stopper den
    // ikke: kallet går til flaten raden står på, og brukerens inntasting går ikke tapt.
    void queue(row, (at) =>
      born === documentEpoch() ? evaluate(at(), source, mode, advance, composed) : undefined,
    ).catch(fail);
  }

  /** Neste steg på en rad: svaret føres videre i en ny rad (`$n`). */
  function next(from: number, mode: CasMode) {
    append(mode === "solve" ? `$${from} = 0` : `$${from}`, mode);
  }

  /**
   * Regn ut `source` i en ny rad nederst, som blir den aktive. Et uferdig utkast i komponisten
   * flyttes ett hakk ned, så det ikke havner på den nye raden.
   */
  /**
   * Alt+D og «Ny deloppgave»: motoren legger neste ledige merke (`d)`) til nederst (P3) og sier
   * hvilken rad det ble; grensesnittet sender ikke noe radnummer (review F1). Kallet venter på sin
   * tur i køen, så to raske trykk gir to bokstaver. Det som hørte til feltet nederst (utkastet,
   * feilen på det og det som venter i køen, som Enter rett etter Alt+D), flyttes ned under merket.
   */
  function newSubtask() {
    const born = documentEpoch();
    void evaluations(async () => {
      if (born !== documentEpoch()) return;
      const inComposer = onScreen() && current() === count() + 1;
      evaluating++;
      const result = await change(onHome(() => api.casAddSubtask())).finally(() => evaluating--);
      if (!result || born !== documentEpoch()) return;
      if (result.status === "error") {
        if (onScreen()) inform(() => errorText(result), "error");
        return;
      }
      // Lytteren på radene venter mens en utregning pågår, så flyttingen gjøres her (review F4).
      // Utkastene og køen hører til panelets flate, også når en annen flate vises nå.
      const shift: RowShift = { at: result.row.row - 1, delta: 1 };
      setDrafts((all) => {
        const next: Drafts = {};
        for (const [key, text] of Object.entries(all)) {
          const to = movedRow(Number(key), shift);
          if (to !== undefined) next[to] = text;
        }
        return next;
      });
      listener(shift);
      if (inComposer && onScreen()) focusRow(count() + 1);
    }).catch(fail);
  }

  function append(source: string, mode: CasMode) {
    const row = count() + 1;
    const pending = drafts()[row];
    const held = pending !== undefined && pending.trim() !== "";
    if (held) {
      setDrafts((all) => {
        const rest = { ...all, [row + 1]: pending };
        delete rest[row];
        return rest;
      });
    }
    setActive(row);
    const born = documentEpoch();
    void queue(row, async (at) => {
      if (born !== documentEpoch()) return;
      const status = await evaluate(at(), source, mode, false, true);
      // Feilet raden, får utkastet plassen tilbake (på flaten det hører til), og feilen sies i en beskjed.
      const now = at();
      if (born !== documentEpoch() || !held || status === "ok") return;
      const failed = error();
      setError(undefined);
      setDrafts((all) => {
        const rest = { ...all, [now]: pending };
        delete rest[now + 1];
        return rest;
      });
      if (failed && onScreen()) inform(() => errorText(failed), "error");
    }).catch(fail);
  }

  /**
   * Regn ut raden. Svaret brukes på flaten kallet gjaldt, også når en annen flate vises nå; da rører
   * det bare utkastene. Gir statusen, eller `undefined` når kallet feilet eller dokumentet er byttet.
   * `composed`: raden var feltet nederst da den ble sendt inn (når en annen flate vises nå, er
   * `count()` ikke denne flatens).
   */
  async function evaluate(
    row: number,
    source: string,
    mode: CasMode,
    advance: boolean,
    composed: boolean,
  ) {
    const born = documentEpoch();
    const fromComposer = onScreen() ? row === count() + 1 : composed;
    evaluating++;
    const result = await change(onHome(() => api.casEval(row, source, mode))).finally(
      () => evaluating--,
    );
    if (!result || born !== documentEpoch()) return undefined;
    const here = onScreen();
    // Har brukeren gått videre i mellomtiden, blir markøren stående.
    const stayed = here && current() === row;
    // Raden slik den står nå: utkastet, ellers den lagrede (som svaret er, når flaten ikke vises).
    const now = () =>
      drafts()[row] ?? (result.status === "ok" ? (savedInput(row) ?? result.row.input) : undefined);
    if (result.status === "error") {
      setDraft(row, source);
      if (here) setError({ ...result, source, row });
    } else if (now() === source || now() === result.row.input) {
      // Er raden skrevet videre på, beholdes det nye utkastet.
      setDraft(row, undefined);
    } else if (fromComposer) {
      // Det som ble skrevet i feltet nederst mens svaret ventet, hører til den neste raden: feltet
      // nederst er nå rad `row + 1`.
      const typed = drafts()[row];
      setDrafts((all) => {
        const rest = { ...all, [row + 1]: typed };
        delete rest[row];
        return rest;
      });
    }
    if (stayed) focusRow(advance && result.status === "ok" ? row + 1 : row);
    // Svaret leses opp; feil har sin egen varsling.
    if (here && result.status === "ok") {
      const { output, error, fromFigure } = result.row;
      // Navnene fra figuren leses opp sammen med svaret; ellers høres bare tallet.
      const explained = fromFigure ? `. ${errorText(fromFigure)}` : "";
      if (output) announce(`${t("a11y.row", { row })}: ${await speak(output.text)}${explained}`);
      else if (error) announce(`${t("a11y.row", { row })}: ${errorText(error)}`);
    }
    return result.status;
  }

  /**
   * Raden som spør med «Lag glidere» og som Skift+Enter i felt `row` svarer på: raden selv når
   * den er lagret og uendret, eller raden over når feltet nederst er tomt (som knappene der).
   */
  function askingSliders(row: number): number | undefined {
    const asks = (n: number) => (casRows()[n - 1]?.undefinedNames ?? []).length > 0;
    if (row <= count() && !changed(row) && asks(row)) return row;
    if (row === count() + 1 && text(row).trim() === "" && asks(row - 1)) return row - 1;
    return undefined;
  }

  function keys(event: KeyboardEvent, row: number) {
    if (event.isComposing) return;
    // Alt+D: ny deloppgave. Tasten, ikke tegnet: ⌥D gir ∂ på Mac (P6).
    if (isNewSubtaskKey(event)) {
      event.preventDefault();
      newSubtask();
      return;
    }
    if (
      createSlidersKey(
        event,
        error()?.row === row ? error() : undefined,
        () => void show(row, true, true),
      )
    ) {
      return;
    }
    const asking = askingSliders(row);
    const plain = !event.ctrlKey && !event.metaKey && !event.altKey;
    if (event.key === "Enter" && event.shiftKey && plain && asking !== undefined) {
      event.preventDefault();
      void show(asking, true, true);
      return;
    }
    if (event.key === "Enter") {
      const mode = event.ctrlKey || event.metaKey ? "numeric" : event.altKey ? "keep" : undefined;
      run(row, mode ?? enterMode(row), true);
    } else if (event.key === "ArrowUp") focusRow(row - 1);
    else if (event.key === "ArrowDown") focusRow(row + 1);
    else if (event.key === "Escape" && casRows()[row - 1] && changed(row)) discard(row);
    else if (!casRowKeys(ctx, event, row)) return;
    event.preventDefault();
  }

  // Escape tar tilbake den lagrede raden; det forkastede kan hentes igjen. Den nye
  // raden nederst har ingenting å gå tilbake til, og beholder teksten.
  function discard(row: number) {
    const draft = drafts()[row];
    const saved = casRows()[row - 1]?.input;
    setDraft(row, undefined);
    inform(() => t("flow.casDiscarded", { row }), "info", {
      action: {
        label: () => t("flow.undo"),
        run: () => {
          setDrafts((all) => ({ ...all, [row]: draft }));
          if (list?.isConnected) focusRow(row);
        },
      },
      valid: () => drafts()[row] === undefined && casRows()[row - 1]?.input === saved,
    });
  }

  function reference(row: number, copy: boolean) {
    focusRow(current() > row ? current() : count() + 1);
    insert(`${copy ? "#" : "$"}${row}`);
  }

  async function remove(row: number) {
    setDrafts({});
    setError(undefined);
    const report = await change(onHome(() => api.casDelete(row)));
    // Forsvant det mer enn raden eier, sies det hva, med angre (som Utforsk gjorde).
    // Er en annen flate kommet fram i mellomtiden, er angre-meldingen og fokuset ikke hennes.
    if (!onScreen()) return;
    const others = report?.dependents ?? [];
    if (report && others.length > 0) {
      const key = others.length === 1 ? "flow.deletedOne" : "flow.deletedMany";
      const values = { name: report.name, count: others.length, others: others.join(", ") };
      informStep(() => t(key, values), report.revision);
    }
    focusRow(Math.min(row, count() + 1));
  }

  /**
   * Vis eller skjul raden. Går gjennom køen: «Lag glidere» setter inn rader over raden, og det som
   * venter på en rad, skal regnes ut før det og følge raden etter det (U1).
   */
  async function show(row: number, shown: boolean, createSliders = false) {
    await queue(row, async (at) => {
      const result = await change(onHome(() => api.casShow(at(), shown, createSliders)));
      const now = at();
      if (result?.status === "error") setError({ ...result, source: text(now), row: now });
      else setError(undefined);
    }).catch(fail);
  }

  async function flip(row: number) {
    const result = await change(onHome(() => api.casFlip(row)));
    if (result?.status === "error") setError({ ...result, source: text(row), row });
    else setError(undefined);
  }

  /** Velg hvordan raden leses; inntastingen står som den er. */
  async function interpret(row: number, choice: Interpretation | undefined) {
    const result = await change(onHome(() => api.casInterpret(row, choice)));
    if (result?.status === "error") setError({ ...result, source: text(row), row });
    else setError(undefined);
  }

  /**
   * «Flytt til 3D»: motoren flytter raden til rommet og velger det. Raden står ikke lenger i 2D, så
   * utkastene under den flyttes opp, og fanen byttes til 3D.
   */
  async function moveToSpace(row: number) {
    // Ett klikk om gangen: etter første flytting har neste rad rykket opp til samme nummer.
    if (moving) return;
    moving = true;
    try {
      // Raden legges sist i 3D. Et utkast nederst der (rad etter de lagrede) flyttes ned én, så Enter
      // ikke erstatter den flyttede raden.
      const before = (await onSurface("space", () => api.casRows())).length;
      await onHome(() => api.casMoveToSpace(row));
      updateDrafts(homeTask(), "space", (all) => {
        const next: Drafts = {};
        for (const [key, text] of Object.entries(all)) {
          const at = Number(key);
          next[at > before ? at + 1 : at] = text;
        }
        return next;
      });
    } catch (reason) {
      return fail(reason);
    } finally {
      moving = false;
    }
    setError(undefined);
    setDrafts((all) => {
      const next: Drafts = {};
      for (const [key, text] of Object.entries(all)) {
        const at = Number(key);
        if (at !== row) next[at > row ? at - 1 : at] = text;
      }
      return next;
    });
    setApp("threeD");
  }

  /** «Mente du: …»: raden regnes ut på nytt med teksten motoren foreslo. */
  function rewrite(row: number, source: string) {
    setDraft(row, source);
    run(row, "exact", false, source);
  }

  /**
   * Gjør den nektede `a = 3` om til `a == 3` (Q13); motoren skriver om teksten som ett angresteg.
   * `input` er teksten eleven så på knappen: er raden en annen nå, gjør motoren ingenting.
   */
  async function check(row: number, input: string) {
    const result = await change(onHome(() => api.casCheck(row, input)));
    if (result?.status === "error") setError({ ...result, source: text(row), row });
    else {
      setError(undefined);
      setDraft(row, undefined);
    }
  }

  const readingItems = (row: number): MenuItem[] => {
    const now = casRows()[row - 1]?.interpretation?.reading;
    return (["definition", "equation"] as const).map((choice) => ({
      label: t(choice === "definition" ? "cas.tag.definition" : "cas.tag.equation"),
      checked: now === choice,
      run: () => void interpret(row, choice),
    }));
  };

  function substitute(variable: string, value: string) {
    const row = substituting();
    if (row === undefined) return;
    setSubstituting(undefined);
    const born = documentEpoch();
    onHome(() => api.casSubstitution(row, text(row), variable, value)).then((found) => {
      if (born !== documentEpoch()) return;
      if (!found) return focusRow(row);
      setDraft(found.row, found.source);
      run(found.row, "exact", false, found.source);
    }, fail);
  }

  function fillComposer(value: string) {
    const row = count() + 1;
    const field = () =>
      list?.parentElement?.querySelector<HTMLInputElement>(`[data-cas-row="${row}"]`);
    if (text(row).trim() === "") {
      setDraft(row, value);
      focusRow(row);
      field()?.setSelectionRange(value.length, value.length);
      return;
    }
    // Et halvferdig utkast går ikke tapt: malen settes inn ved markøren (U6).
    focusRow(row);
    const input = field();
    if (!input) return;
    const start = input.selectionStart ?? input.value.length;
    input.setRangeText(value, start, input.selectionEnd ?? start, "end");
    input.dispatchEvent(new Event("input", { bubbles: true }));
  }

  const composer = () => count() + 1;
  const composerFailure = () => (error()?.row === composer() ? error() : undefined);
  const modeLabel = (mode: CasMode) => t(`cas.mode.${mode}` as Key);

  const ctx: CasCtx = {
    setList: (el) => (list = el),
    drafts,
    setDrafts,
    active,
    setActive,
    error,
    setError,
    substituting,
    setSubstituting,
    more,
    setMore,
    reading,
    setReading,
    count,
    current,
    composer,
    composerFailure,
    text,
    changed,
    enterMode,
    modeLabel,
    focusRow,
    setDraft,
    run,
    next,
    append,
    newSubtask,
    fillComposer,
    keys,
    reference,
    remove,
    show,
    flip,
    interpret,
    check,
    moveToSpace,
    rewrite,
    substitute,
    moreItems: (row) => {
      const saved = row <= count();
      const go = (mode: CasMode) => (saved ? next(row, mode) : run(row, mode, false));
      // En figurrad (sirkel, mangekant …) regnes ikke videre på; menyen har bare objektvalgene.
      const figure = !!casRows()[row - 1]?.figure;
      return [
        ...(figure
          ? []
          : [
              ...MORE.map((mode) => ({ label: modeLabel(mode), run: () => go(mode) })),
              { label: t("cas.mode.substitute"), run: () => setSubstituting(row) },
            ]),
        ...casRowMenuItems(ctx, row),
        ...(saved ? [{ label: t("cas.delete", { row }), run: () => void remove(row) }] : []),
      ];
    },
    readingItems,
  };
  return ctx;
}
