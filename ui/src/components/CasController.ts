// Tilstanden og handlingene i CAS-flaten: utkast, aktiv rad, feil, menyer og utregning. Komponentene
// (CasLog, CasRow, CasComposer, CasNextSteps) leser og kaller bare gjennom `CasCtx`. Alt regnes ut i
// Rust; her styres bare hva som vises og sendes.
import { createSignal, type Accessor, type Setter } from "solid-js";
import { api, type CasMode, type Interpretation } from "../api";
import { documentEpoch, onNewDocument } from "../documentScope";
import { errorText, t, type Key } from "../i18n";
import { insert } from "../keyboard";
import { casRows, change, fail } from "../state";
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

// Uferdige inntastinger overlever bytte av delapp.
const [drafts, setDrafts] = createSignal<Record<number, string>>({});
// Utkastene viser til radene i dokumentet.
onNewDocument(() => setDrafts({}));

/** Det CAS-komponentene deler. Lages én gang per `CasPanel`. */
export interface CasCtx {
  /** Lista med radene; `CasLog` setter den. */
  setList: (el: HTMLOListElement) => void;
  drafts: Accessor<Record<number, string>>;
  setDrafts: Setter<Record<number, string>>;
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
  /** Utregninger fra panelet som pågår; verktøy som lager rader, ser på denne. */
  evaluating: () => number;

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
  /** Sett `text` i inntastingen nederst og markøren etter den. */
  fillComposer: (text: string) => void;
  keys: (event: KeyboardEvent, row: number) => void;
  reference: (row: number, copy: boolean) => void;
  remove: (row: number) => Promise<void>;
  show: (row: number, shown: boolean, createSliders?: boolean) => Promise<void>;
  flip: (row: number) => Promise<void>;
  interpret: (row: number, choice: Interpretation | undefined) => Promise<void>;
  substitute: (variable: string, value: string) => void;
  moreItems: (row: number) => MenuItem[];
  readingItems: (row: number) => MenuItem[];
}

export function createCasController(): CasCtx {
  let list: HTMLOListElement | undefined;
  const [active, setActive] = createSignal<number>();
  const [error, setError] = createSignal<RowFailure>();
  const [substituting, setSubstituting] = createSignal<number>();
  const [more, setMore] = createSignal<MenuAt>();
  const [reading, setReading] = createSignal<MenuAt>();
  /** Utregningene kjøres i rekkefølge, så en Enter som kommer tett ikke går tapt. */
  const evaluations = serial();
  let evaluating = 0;

  const count = () => casRows().length;
  const current = () => Math.min(active() ?? count() + 1, count() + 1);
  const text = (row: number) => drafts()[row] ?? casRows()[row - 1]?.input ?? "";
  const changed = (row: number) => {
    const draft = drafts()[row];
    return draft !== undefined && draft !== (casRows()[row - 1]?.input ?? "");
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
    const own = casRows()[row - 1]?.mode;
    return own && COMMANDS.includes(own) ? own : "exact";
  };

  function run(row: number, mode: CasMode, advance: boolean) {
    let source = text(row);
    // En knapp på den tomme raden virker på svaret over.
    if (source.trim() === "" && !advance && row > 1 && row === count() + 1) source = `$${row - 1}`;
    if (source.trim() === "") return focusRow(row);
    const born = documentEpoch();
    // En utregning som venter i køen, skal ikke havne i et nytt dokument.
    void evaluations(() =>
      born === documentEpoch() ? evaluate(row, source, mode, advance) : undefined,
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
    void evaluations(async () => {
      if (born !== documentEpoch()) return;
      await evaluate(row, source, mode, false);
      // Feilet raden, får utkastet plassen tilbake, og feilen sies i en beskjed.
      if (born !== documentEpoch() || !held || count() >= row) return;
      const failed = error();
      setError(undefined);
      setDrafts((all) => {
        const rest = { ...all, [row]: pending };
        delete rest[row + 1];
        return rest;
      });
      if (failed) inform(() => errorText(failed), "error");
    }).catch(fail);
  }

  /** Radene som viser et objekt med navn nå; til `sayTakeover`. */
  const owners = () => new Set(casRows().filter((r) => r.shown && r.defines).map((r) => r.row));

  /**
   * Har rad `row` tatt over objektet en annen rad viste (`f(x) := x^2` etter `f(x) := x`), sies
   * det fra med angre, slik Utforsk sa fra når en definisjon ble erstattet.
   */
  function sayTakeover(row: number, before: Set<number>) {
    const old = casRows().find((r) => r.replacedBy === row && before.has(r.row));
    const name = old?.defines;
    if (name) informStep(() => t("flow.redefined", { name }));
  }

  async function evaluate(row: number, source: string, mode: CasMode, advance: boolean) {
    const born = documentEpoch();
    const fromComposer = row === count() + 1;
    const before = owners();
    evaluating++;
    const result = await change(api.casEval(row, source, mode)).finally(() => evaluating--);
    if (!result || born !== documentEpoch()) return;
    if (result.status === "ok") sayTakeover(row, before);
    // Har brukeren gått videre i mellomtiden, blir markøren stående.
    const stayed = current() === row;
    if (result.status === "error") {
      setDraft(row, source);
      setError({ ...result, source, row });
    } else if (text(row) === source || text(row) === result.row.input) {
      // Er raden skrevet videre på, beholdes det nye utkastet.
      setDraft(row, undefined);
    } else if (fromComposer) {
      // Det som ble skrevet i feltet nederst mens svaret ventet, hører til den neste raden: feltet
      // nederst er nå rad `row + 1`.
      const typed = drafts()[row];
      setDrafts((all) => {
        const rest = { ...all, [row + 1]: typed! };
        delete rest[row];
        return rest;
      });
    }
    if (stayed) focusRow(advance && result.status === "ok" ? row + 1 : row);
    // Svaret leses opp; feil har sin egen varsling.
    if (result.status === "ok") {
      const { output, error, fromFigure } = result.row;
      // Navnene fra figuren leses opp sammen med svaret; ellers høres bare tallet.
      const explained = fromFigure ? `. ${errorText(fromFigure)}` : "";
      if (output) announce(`${t("a11y.row", { row })}: ${await speak(output.text)}${explained}`);
      else if (error) announce(`${t("a11y.row", { row })}: ${errorText(error)}`);
    }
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
    if (createSlidersKey(event, error()?.row === row ? error() : undefined, () => void show(row, true, true))) {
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
    else if (!casRowKeys(event, row)) return;
    event.preventDefault();
  }

  // Escape tar tilbake den lagrede raden; det forkastede kan hentes igjen. Den nye
  // raden nederst har ingenting å gå tilbake til, og beholder teksten.
  function discard(row: number) {
    const draft = drafts()[row]!;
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
    const report = await change(api.casDelete(row));
    // Forsvant det mer enn raden eier, sies det hva, med angre (som Utforsk gjorde).
    const others = report?.dependents ?? [];
    if (report && others.length > 0) {
      const key = others.length === 1 ? "flow.deletedOne" : "flow.deletedMany";
      const values = { name: report.name, count: others.length, others: others.join(", ") };
      informStep(() => t(key, values), report.revision);
    }
    focusRow(Math.min(row, count() + 1));
  }

  async function show(row: number, shown: boolean, createSliders = false) {
    const before = owners();
    const result = await change(api.casShow(row, shown, createSliders));
    if (result?.status === "error") setError({ ...result, source: text(row), row });
    else {
      setError(undefined);
      if (result) sayTakeover(row, before);
    }
  }

  async function flip(row: number) {
    const result = await change(api.casFlip(row));
    if (result?.status === "error") setError({ ...result, source: text(row), row });
    else setError(undefined);
  }

  /** Velg hvordan raden leses; inntastingen står som den er. */
  async function interpret(row: number, choice: Interpretation | undefined) {
    const result = await change(api.casInterpret(row, choice));
    if (result?.status === "error") setError({ ...result, source: text(row), row });
    else setError(undefined);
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
    const row = substituting()!;
    setSubstituting(undefined);
    const born = documentEpoch();
    api.casSubstitution(row, text(row), variable, value).then((found) => {
      if (born !== documentEpoch()) return;
      if (!found) return focusRow(row);
      setDraft(found.row, found.source);
      run(found.row, "exact", false);
    }, fail);
  }

  function fillComposer(value: string) {
    const row = count() + 1;
    setDraft(row, value);
    focusRow(row);
    const field = list?.parentElement?.querySelector<HTMLInputElement>(`[data-cas-row="${row}"]`);
    field?.setSelectionRange(value.length, value.length);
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
    evaluating: () => evaluating,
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
    fillComposer,
    keys,
    reference,
    remove,
    show,
    flip,
    interpret,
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
