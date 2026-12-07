// Kodeeditoren: CodeMirror 6 med Python-syntaks, navneforslag uten støy (pythonCompletion.ts),
// sanntidssjekk med Ruff (pythonLint.ts), markering av feillinjen og en synlig vei ut av Tab
// (Esc og deretter Tab). Forslag, sjekk og linjebryting kan slås av og på mens editoren er åpen.
import { closeBrackets, closeBracketsKeymap, completionStatus, currentCompletions } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentLess, indentMore } from "@codemirror/commands";
import { python as python_ } from "@codemirror/lang-python";
import { bracketMatching, HighlightStyle, indentOnInput, indentUnit, syntaxHighlighting } from "@codemirror/language";
import { Compartment, EditorSelection, EditorState, StateEffect, StateField } from "@codemirror/state";
import {
  Decoration,
  drawSelection,
  EditorView,
  GutterMarker,
  gutter,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
} from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { createEffect, onCleanup, onMount, untrack } from "solid-js";
import { openPythonHelp } from "../help";
import { t } from "../i18n";
import { completion, type CompletionSettings } from "./pythonCompletion";
import { liveCheck } from "./pythonLint";

/** Fem syntaksfarger, resten er vanlig blekk. Fargene kommer fra CSS-variabler. */
const highlight = HighlightStyle.define([
  {
    tag: [tags.keyword, tags.controlKeyword, tags.definitionKeyword, tags.moduleKeyword, tags.operatorKeyword, tags.bool, tags.null],
    color: "var(--syn-keyword)",
  },
  { tag: [tags.string, tags.special(tags.string)], color: "var(--syn-string)" },
  { tag: tags.number, color: "var(--syn-number)" },
  { tag: tags.comment, color: "var(--syn-comment)", fontStyle: "italic" },
  {
    tag: [tags.function(tags.definition(tags.variableName)), tags.definition(tags.className)],
    color: "var(--syn-def)",
  },
]);

const editorTheme = EditorView.theme({
  "&": { height: "100%", fontSize: "var(--code-size)", backgroundColor: "var(--surface)", color: "var(--ink)" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "var(--code-font)", lineHeight: "1.5", fontVariantLigatures: "none" },
  ".cm-content": { caretColor: "var(--ink)", padding: "8px 0" },
  ".cm-gutters": { backgroundColor: "var(--panel)", color: "var(--muted)", border: "none" },
  ".cm-activeLine": { backgroundColor: "var(--code-active-line)" },
  ".cm-activeLineGutter": { backgroundColor: "var(--code-active-line)", color: "var(--ink)" },
  "&.cm-focused .cm-cursor": { borderLeftColor: "var(--ink)", borderLeftWidth: "2px" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": {
    backgroundColor: "var(--code-selection) !important",
  },
  ".cm-error-line": {
    backgroundColor: "var(--danger-soft)",
    textDecoration: "underline wavy var(--danger)",
    textUnderlineOffset: "4px",
  },
  ".cm-error-gutter": { width: "1.4em" },
  ".cm-error-marker": { color: "var(--danger)", fontWeight: "700", textAlign: "center" },
  ".cm-tooltip": { border: "1px solid var(--field-line)", backgroundColor: "var(--surface)", color: "var(--ink)" },
  ".cm-tooltip.cm-tooltip-autocomplete > ul": { fontFamily: "var(--code-font)", maxHeight: "12em" },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li": { padding: "2px 10px" },
  ".cm-tooltip-autocomplete ul li[aria-selected]": { backgroundColor: "var(--accent)", color: "var(--accent-ink)" },
  ".cm-completionMatchedText": { textDecoration: "none", fontWeight: "700" },
  ".cm-lintRange-error": {
    backgroundImage: "none",
    textDecoration: "underline wavy var(--danger)",
    textDecorationSkipInk: "none",
    textUnderlineOffset: "4px",
  },
  ".cm-tooltip-lint": { fontFamily: "var(--ui-font, inherit)", maxWidth: "32em" },
  ".cm-diagnostic-error": { borderLeftColor: "var(--danger)" },
});

const setErrorLine = StateEffect.define<number | null>();
/** Linjenummeret som er markert som feil, eller null. Forsvinner når koden endres. */
const errorLine = StateField.define<number | null>({
  create: () => null,
  update(line, tr) {
    for (const effect of tr.effects) if (effect.is(setErrorLine)) line = effect.value;
    if (tr.docChanged) return null;
    return line !== null && line <= tr.state.doc.lines ? line : null;
  },
  provide: (field) =>
    EditorView.decorations.compute([field], (state) => {
      const line = state.field(field);
      return line === null
        ? Decoration.none
        : Decoration.set([Decoration.line({ class: "cm-error-line" }).range(state.doc.line(line).from)]);
    }),
});

class ErrorMarker extends GutterMarker {
  toDOM() {
    const mark = document.createElement("span");
    mark.className = "cm-error-marker";
    mark.textContent = "!";
    mark.setAttribute("aria-hidden", "true");
    return mark;
  }
}
const errorMarker = new ErrorMarker();
const errorGutter = gutter({
  class: "cm-error-gutter",
  lineMarker: (view, line) => {
    const marked = view.state.field(errorLine);
    return marked !== null && view.state.doc.lineAt(line.from).number === marked ? errorMarker : null;
  },
  lineMarkerChange: (update) => update.startState.field(errorLine) !== update.state.field(errorLine),
});

/** Escape og deretter Tab flytter fokus ut av editoren i stedet for å rykke inn. */
const escapedAt = StateEffect.define<number>();
const leaveField = StateField.define<number>({
  create: () => 0,
  update(value, tr) {
    for (const effect of tr.effects) if (effect.is(escapedAt)) return effect.value;
    return tr.docChanged || tr.selection ? 0 : value;
  },
});

/** Eleven trykket Escape nettopp, så Tab skal flytte fokus. */
const leaving = (view: EditorView) => Date.now() - view.state.field(leaveField) < 3000;

export interface EditorHandle {
  /** Hovedprogrammet. */
  getCode(): string;
  setCode(code: string): void;
  /** Teksten i en av de andre filene (eller hovedprogrammet med nøkkelen ""). */
  getText(key: string): string | null;
  /** Bytt ut teksten i en fil, for eksempel når programmet har skrevet til den. */
  setText(key: string, text: string): void;
  /** Glem en slettet fil. */
  forget(key: string): void;
  focus(): void;
  /** Flytt markøren til begynnelsen av linjen, vis den og gi editoren fokus. */
  goToLine(line: number): void;
}

/** Dokumentet som vises: hovedprogrammet (nøkkel "") eller en annen fil. */
export interface EditorDocument {
  key: string;
  /** Teksten første gang dokumentet vises; senere eier editoren den. */
  text: string;
  /** Python (.py) får syntaksfarger, forslag og sanntidssjekk; data (.csv, .txt) bare tekst. */
  python: boolean;
  /** Navnet til skjermleseren, for eksempel «Kode, data.csv». */
  label: string;
}

export default function PythonEditor(props: {
  document: EditorDocument;
  onChange: (key: string, text: string) => void;
  onRun: () => void;
  /** Linjen som skal markeres som feil i dokumentet som vises, eller null. */
  errorLine: number | null;
  completion: CompletionSettings;
  /** Sanntidssjekk med Ruff. */
  liveCheck: boolean;
  /** Bryt lange linjer i stedet for å rulle sidelengs. */
  wrap: boolean;
  /** Kort tekst til skjermleseren, for eksempel antall forslag. */
  onAnnounce: (text: string) => void;
  ref: (handle: EditorHandle) => void;
}) {
  let host!: HTMLDivElement;
  let view: EditorView | undefined;
  const language = new Compartment();
  const completing = new Compartment();
  const checking = new Compartment();
  const wrapping = new Compartment();
  const labelling = new Compartment();
  const announce = (text: string) => props.onAnnounce(text);
  /** Hver fil har sin egen tilstand, med egen angrehistorikk og markør. */
  const states = new Map<string, EditorState>();
  let shown = props.document.key;
  let lastStatus: string | null = null;

  /** F1: hjelp for Python, med ordet ved markøren (eller det markerte) som søk. */
  function help(v: EditorView) {
    const { main } = v.state.selection;
    const word = main.empty ? v.state.wordAt(main.head) : main;
    const text = word ? v.state.sliceDoc(word.from, word.to) : "";
    openPythonHelp(text.length <= 40 ? text.trim() : "", insert);
    return true;
  }

  /**
   * Sett et eksempelprogram inn på en egen linje under markøren, eller på den tomme linjen
   * markøren står på, og gi editoren fokus.
   */
  function insert(code: string) {
    if (!view) return;
    const line = view.state.doc.lineAt(view.state.selection.main.head);
    const blank = line.text.trim() === "";
    const text = blank ? code : `\n${code}`;
    const from = blank ? line.from : line.to;
    view.dispatch({
      changes: { from, to: line.to, insert: text },
      selection: EditorSelection.cursor(from + text.length),
      scrollIntoView: true,
      userEvent: "input",
    });
    view.focus();
  }

  const run = () => {
    props.onRun();
    return true;
  };

  /** Det som avhenger av innstillingene og av om dokumentet er Python. */
  function settings(python: boolean, label: string) {
    return [
      language.reconfigure(python ? python_() : []),
      completing.reconfigure(python ? completion({ ...props.completion }) : []),
      checking.reconfigure(python ? liveCheck(props.liveCheck, announce) : []),
      wrapping.reconfigure(props.wrap ? EditorView.lineWrapping : []),
      labelling.reconfigure(contentLabel(label)),
    ];
  }

  const contentLabel = (label: string) =>
    EditorView.contentAttributes.of({ "aria-label": label, "aria-describedby": "python-editor-hint" });

  function createState(doc: string, key: string, python: boolean, label: string) {
    return EditorState.create({
      doc,
      extensions: [
        lineNumbers(),
        errorGutter,
        highlightActiveLineGutter(),
        highlightActiveLine(),
        drawSelection(),
        history(),
        indentUnit.of("    "),
        EditorState.tabSize.of(4),
        indentOnInput(),
        bracketMatching(),
        closeBrackets(),
        language.of(python ? python_() : []),
        completing.of(python ? completion(props.completion) : []),
        checking.of(python ? liveCheck(props.liveCheck, announce) : []),
        wrapping.of(props.wrap ? EditorView.lineWrapping : []),
        labelling.of(contentLabel(label)),
        syntaxHighlighting(highlight),
        editorTheme,
        errorLine,
        leaveField,
        keymap.of([
          { key: "Shift-Enter", run },
          { key: "Mod-Enter", run },
          { key: "F1", run: help },
          {
            key: "Escape",
            run: (v) => {
              v.dispatch({ effects: escapedAt.of(Date.now()) });
              return false;
            },
          },
          {
            key: "Tab",
            // Rett etter Escape: la nettleseren flytte fokus videre.
            run: (v) => (leaving(v) ? false : indentMore(v)),
            shift: (v) => (leaving(v) ? false : indentLess(v)),
          },
          ...closeBracketsKeymap,
          ...defaultKeymap,
          ...historyKeymap,
        ]),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) props.onChange(key, update.state.doc.toString());
          const status = completionStatus(update.state);
          if (status === "active" && lastStatus !== "active")
            props.onAnnounce(t("python.say.completions", { n: currentCompletions(update.state).length }));
          lastStatus = status;
        }),
      ],
    });
  }

  /** Tilstanden til en fil som ikke vises nå (eller den som vises). */
  const stateOf = (key: string) => (key === shown ? view!.state : states.get(key));

  function replace(key: string, text: string) {
    if (key === shown) view!.dispatch({ changes: { from: 0, to: view!.state.doc.length, insert: text } });
    else {
      const state = states.get(key);
      if (state) states.set(key, state.update({ changes: { from: 0, to: state.doc.length, insert: text } }).state);
    }
  }

  onMount(() => {
    const doc = props.document;
    view = new EditorView({ parent: host, state: createState(doc.text, doc.key, doc.python, doc.label) });
    props.ref({
      getCode: () => stateOf("")?.doc.toString() ?? "",
      setCode: (code) => replace("", code),
      getText: (key) => stateOf(key)?.doc.toString() ?? null,
      setText: replace,
      forget: (key) => void states.delete(key),
      focus: () => view!.focus(),
      goToLine(line) {
        const target = view!.state.doc.line(Math.min(Math.max(line, 1), view!.state.doc.lines));
        view!.dispatch({
          selection: EditorSelection.cursor(target.from),
          effects: EditorView.scrollIntoView(target.from, { y: "center" }),
        });
        view!.focus();
      },
    });
  });

  // Bytt dokument: ta vare på tilstanden til det forrige, og vis det nye med dagens innstillinger.
  createEffect(() => {
    const doc = props.document;
    if (!view || doc.key === shown) return;
    states.set(shown, view.state);
    shown = doc.key;
    view.setState(states.get(doc.key) ?? createState(doc.text, doc.key, doc.python, doc.label));
    states.delete(doc.key);
    // Feillinjen hører til fila som vises nå; effekten for den kan ha kjørt før dokumentet byttet.
    view.dispatch({ effects: settings(doc.python, doc.label) });
    view.dispatch({ effects: setErrorLine.of(untrack(() => props.errorLine)) });
  });

  createEffect(() => {
    const python = props.document.python;
    const label = props.document.label;
    // Leses her, så effekten kjører på nytt når et av valgene endres.
    void [props.completion.enabled, props.completion.keywords, props.liveCheck, props.wrap];
    view?.dispatch({ effects: settings(python, label) });
  });
  createEffect(() => {
    const line = props.errorLine;
    view?.dispatch({ effects: setErrorLine.of(line) });
  });

  onCleanup(() => view?.destroy());

  return <div class="python-code" ref={host} />;
}
