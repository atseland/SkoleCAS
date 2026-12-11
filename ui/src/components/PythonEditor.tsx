// Kodeeditoren: CodeMirror 6 med Python-syntaks, navneforslag uten støy (pythonCompletion.ts),
// sanntidssjekk med Ruff (pythonLint.ts), markering av feillinjen og en synlig vei ut av Tab
// (Esc og deretter Tab). Forslag, sjekk og linjebryting kan slås av og på mens editoren er åpen.
import {
  closeBrackets,
  closeBracketsKeymap,
  completionStatus,
  currentCompletions,
} from "@codemirror/autocomplete";
import {
  defaultKeymap,
  history,
  historyKeymap,
  indentLess,
  indentMore,
} from "@codemirror/commands";
import { python as python_ } from "@codemirror/lang-python";
import {
  bracketMatching,
  HighlightStyle,
  indentOnInput,
  indentUnit,
  syntaxHighlighting,
  syntaxTree,
} from "@codemirror/language";
import {
  Compartment,
  EditorSelection,
  EditorState,
  StateEffect,
  StateField,
} from "@codemirror/state";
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
  ViewPlugin,
  type DecorationSet,
  type ViewUpdate,
} from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { createEffect, createSignal, onSettled, untrack } from "solid-js";
import { openPythonHelp } from "../help";
import { t } from "../i18n";
import { completion, type CompletionSettings } from "./pythonCompletion";
import { liveCheck } from "./pythonLint";

/** Fem syntaksfarger, resten er vanlig blekk. Fargene kommer fra CSS-variabler. */
const highlight = HighlightStyle.define([
  {
    tag: [
      tags.keyword,
      tags.controlKeyword,
      tags.definitionKeyword,
      tags.moduleKeyword,
      tags.operatorKeyword,
      tags.bool,
      tags.null,
    ],
    color: "var(--syn-keyword)",
  },
  { tag: [tags.string, tags.special(tags.string)], color: "var(--syn-string)" },
  { tag: tags.number, color: "var(--syn-number)" },
  { tag: tags.comment, color: "var(--syn-comment)", fontStyle: "italic" },
  { tag: tags.function(tags.variableName), fontWeight: "700" },
  {
    tag: [tags.function(tags.definition(tags.variableName)), tags.definition(tags.className)],
    color: "var(--syn-def)",
  },
]);

const editorTheme = EditorView.theme({
  "&": {
    height: "100%",
    fontSize: "var(--code-size)",
    backgroundColor: "var(--flate)",
    color: "var(--blekk)",
  },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": {
    fontFamily: "var(--font-mono)",
    lineHeight: "var(--code-line)",
    fontVariantLigatures: "none",
  },
  ".cm-content": { caretColor: "var(--blekk)", padding: "12px 0" },
  ".cm-line": { padding: "0 16px 0 4px" },
  ".cm-gutters": { backgroundColor: "var(--flate)", color: "var(--blekk-dempet)", border: "none" },
  ".cm-lineNumbers .cm-gutterElement": {
    minWidth: "56px",
    padding: "0 8px 0 0",
    fontSize: "calc(var(--code-size) * 0.88)",
  },
  ".cm-activeLine": { backgroundColor: "var(--papir)" },
  ".cm-activeLineGutter": {
    backgroundColor: "var(--papir)",
    color: "var(--blekk)",
    fontWeight: "700",
  },
  "&.cm-focused .cm-cursor": { borderLeftColor: "var(--blekk)", borderLeftWidth: "2px" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": {
    backgroundColor: "var(--code-selection) !important",
  },
  ".cm-error-line": {
    backgroundColor: "var(--fysikk-flate)",
    textDecoration: "underline wavy var(--penn)",
    textDecorationThickness: "2px",
    textUnderlineOffset: "5px",
  },
  ".cm-error-line.cm-has-word": { textDecoration: "none" },
  ".cm-error-word": {
    textDecoration: "underline wavy var(--penn)",
    textDecorationThickness: "2px",
    textUnderlineOffset: "5px",
  },
  ".cm-error-gutter": { width: "1.4em", backgroundColor: "var(--flate)" },
  ".cm-error-marker": { color: "var(--penn)", fontWeight: "700", textAlign: "center" },
  ".cm-indent": {
    backgroundImage: "linear-gradient(to right, var(--linje) 1.5px, transparent 1.5px)",
    backgroundSize: "4ch 100%",
    backgroundRepeat: "repeat-x",
  },
  ".cm-tooltip": {
    border: "1px solid var(--linje)",
    borderRadius: "var(--radius-m)",
    backgroundColor: "var(--flate)",
    color: "var(--blekk)",
    overflow: "hidden",
  },
  ".cm-tooltip.cm-tooltip-autocomplete > ul": { fontFamily: "var(--font-mono)", maxHeight: "12em" },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li": { padding: "2px 10px" },
  ".cm-tooltip-autocomplete ul li[aria-selected]": {
    backgroundColor: "var(--matte-flate)",
    color: "var(--blekk)",
  },
  ".cm-completionMatchedText": { textDecoration: "none", fontWeight: "700" },
  ".cm-lintRange-error": {
    backgroundImage: "none",
    textDecoration: "underline wavy var(--penn)",
    textDecorationSkipInk: "none",
    textUnderlineOffset: "4px",
  },
  ".cm-tooltip-lint": { fontFamily: "var(--font-tekst)", maxWidth: "32em" },
  ".cm-diagnostic-error": { borderLeftColor: "var(--penn)" },
});

/** Innrykket i begynnelsen av hver linje får en tynn guide for hvert nivå (4 tegn). */
const indentGuides = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = this.build(view);
    }
    update(update: ViewUpdate) {
      if (update.docChanged || update.viewportChanged) this.decorations = this.build(update.view);
    }
    build(view: EditorView) {
      const marks = [];
      for (const { from, to } of view.visibleRanges) {
        for (let pos = from; pos <= to; ) {
          const line = view.state.doc.lineAt(pos);
          const spaces = line.text.search(/[^ ]|$/);
          if (spaces >= 4)
            marks.push(
              Decoration.mark({ class: "cm-indent" }).range(
                line.from,
                line.from + spaces - (spaces % 4),
              ),
            );
          pos = line.to + 1;
        }
      }
      return Decoration.set(marks);
    }
  },
  { decorations: (plugin) => plugin.decorations },
);

const setErrorLine = StateEffect.define<number | null>();
/** Navnet som er feil på feillinjen (for eksempel et feilstavet variabelnavn), eller null. */
const setErrorWord = StateEffect.define<string | null>();
/** Linjenummeret som er markert som feil, eller null. Forsvinner når koden endres. */
const errorLine = StateField.define<number | null>({
  create: () => null,
  update(line, tr) {
    for (const effect of tr.effects) if (effect.is(setErrorLine)) line = effect.value;
    if (tr.docChanged) return null;
    return line !== null && line <= tr.state.doc.lines ? line : null;
  },
});
const errorWord = StateField.define<string | null>({
  create: () => null,
  update(word, tr) {
    for (const effect of tr.effects) if (effect.is(setErrorWord)) word = effect.value;
    return tr.docChanged ? null : word;
  },
});

const escapeRegExp = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** Feillinjen får bakgrunn; står navnet som er feil på linjen, er det bare det som får bølgestrek. */
const errorDecorations = EditorView.decorations.compute([errorLine, errorWord], (state) => {
  const line = state.field(errorLine);
  if (line === null) return Decoration.none;
  const target = state.doc.line(line);
  const word = state.field(errorWord);
  const found = word
    ? [
        ...target.text.matchAll(
          new RegExp(`(?<![\\p{L}\\p{N}_])${escapeRegExp(word)}(?![\\p{L}\\p{N}_])`, "gu"),
        ),
      ]
    : [];
  const marks = found.map((m) =>
    Decoration.mark({ class: "cm-error-word" }).range(
      target.from + m.index,
      target.from + m.index + m[0].length,
    ),
  );
  return Decoration.set(
    [
      Decoration.line({
        class: found.length ? "cm-error-line cm-has-word" : "cm-error-line",
      }).range(target.from),
      ...marks,
    ],
    true,
  );
});

class ErrorMarker extends GutterMarker {
  override toDOM() {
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
    return marked !== null && view.state.doc.lineAt(line.from).number === marked
      ? errorMarker
      : null;
  },
  lineMarkerChange: (update) =>
    update.startState.field(errorLine) !== update.state.field(errorLine),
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
  /** Bytt navnet `wrong` med `right` (hele ord) på en linje; gir false når navnet ikke står der. */
  fixName(line: number, wrong: string, right: string): boolean;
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
  /** Navnet som er feil på feillinjen; bare det får bølgestrek. */
  errorWord: string | null;
  completion: CompletionSettings;
  /** Sanntidssjekk med Ruff. */
  liveCheck: boolean;
  /** Bryt lange linjer i stedet for å rulle sidelengs. */
  wrap: boolean;
  /** Kort tekst til skjermleseren, for eksempel antall forslag. */
  onAnnounce: (text: string) => void;
  /** Markøren flyttet seg: linje og kolonne, begge fra 1. */
  onPosition: (line: number, column: number) => void;
  /** Editoren fikk eller mistet fokus. */
  onFocusChange: (focused: boolean) => void;
  ref: (handle: EditorHandle) => void;
}) {
  let host!: HTMLDivElement;
  let view: EditorView | undefined;
  /**
   * Editoren finnes (laget i `onMount`). Effektene under leser den, så de kjører når den er laget,
   * uansett om de kjører før eller etter `onMount` (Solid 2 kjører dem før).
   */
  const [ready, setReady] = createSignal(false);
  const language = new Compartment();
  const completing = new Compartment();
  const checking = new Compartment();
  const wrapping = new Compartment();
  const labelling = new Compartment();
  const announce = (text: string) => props.onAnnounce(text);
  /** Hver fil har sin egen tilstand, med egen angrehistorikk og markør. */
  const states = new Map<string, EditorState>();
  // oxlint-disable-next-line solid/reactivity -- startverdi; effekten som bytter dokument, holder den oppdatert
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
    EditorView.contentAttributes.of({
      "aria-label": label,
      "aria-describedby": "python-editor-hint",
    });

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
        indentGuides,
        editorTheme,
        errorLine,
        errorWord,
        errorDecorations,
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
        // oxlint-disable-next-line solid/reactivity -- kalles av CodeMirror ved hver endring, som en hendelse
        EditorView.updateListener.of((update) => {
          if (update.docChanged) props.onChange(key, update.state.doc.toString());
          if (update.selectionSet || update.docChanged) {
            const head = update.state.selection.main.head;
            const line = update.state.doc.lineAt(head);
            props.onPosition(line.number, head - line.from + 1);
          }
          if (update.focusChanged) props.onFocusChange(update.view.hasFocus);
          const status = completionStatus(update.state);
          if (status === "active" && lastStatus !== "active")
            props.onAnnounce(
              t("python.say.completions", { n: currentCompletions(update.state).length }),
            );
          lastStatus = status;
        }),
      ],
    });
  }

  onSettled(() => {
    const doc = props.document;
    const editor = new EditorView({
      parent: host,
      // oxlint-disable-next-line solid/reactivity -- redigereren lages én gang; oppryddingen skal ødelegge akkurat den
      state: createState(doc.text, doc.key, doc.python, doc.label),
    });
    view = editor;

    /** Tilstanden til en fil som ikke vises nå (eller den som vises). */
    const stateOf = (key: string) => (key === shown ? editor.state : states.get(key));

    function replace(key: string, text: string) {
      if (key === shown)
        editor.dispatch({ changes: { from: 0, to: editor.state.doc.length, insert: text } });
      else {
        const state = states.get(key);
        if (state)
          states.set(
            key,
            state.update({ changes: { from: 0, to: state.doc.length, insert: text } }).state,
          );
      }
    }

    props.ref({
      getCode: () => stateOf("")?.doc.toString() ?? "",
      setCode: (code) => replace("", code),
      getText: (key) => stateOf(key)?.doc.toString() ?? null,
      setText: replace,
      forget: (key) => void states.delete(key),
      focus: () => editor.focus(),
      fixName(line, wrong, right) {
        const doc = editor.state.doc;
        if (line < 1 || line > doc.lines) return false;
        const target = doc.line(line);
        const pattern = new RegExp(
          `(?<![\\p{L}\\p{N}_])${escapeRegExp(wrong)}(?![\\p{L}\\p{N}_])`,
          "gu",
        );
        // Bare selve navnet: treff i strenger og kommentarer røres ikke (uttrykk i f-strenger er kode).
        const tree = syntaxTree(editor.state);
        const isCode = (pos: number) => {
          for (
            let node: ReturnType<typeof tree.resolveInner> | null = tree.resolveInner(pos, 1);
            node;
            node = node.parent
          ) {
            if (node.name === "FormatReplacement") return true;
            if (node.name === "String" || node.name === "FormatString" || node.name === "Comment")
              return false;
          }
          return true;
        };
        const changes = [...target.text.matchAll(pattern)]
          .filter((m) => isCode(target.from + m.index))
          .map((m) => ({
            from: target.from + m.index,
            to: target.from + m.index + wrong.length,
            insert: right,
          }));
        if (changes.length === 0) return false;
        editor.dispatch({ changes, userEvent: "input" });
        editor.focus();
        return true;
      },
      goToLine(line) {
        const target = editor.state.doc.line(Math.min(Math.max(line, 1), editor.state.doc.lines));
        editor.dispatch({
          selection: EditorSelection.cursor(target.from),
          effects: EditorView.scrollIntoView(target.from, { y: "center" }),
        });
        editor.focus();
      },
    });
    setReady(true);
    return () => editor.destroy();
  });

  // Bytt dokument: ta vare på tilstanden til det forrige, og vis det nye med dagens innstillinger.
  createEffect(
    () => (ready() ? props.document : undefined),
    (doc) => {
      if (!doc || !view || doc.key === shown) return;
      states.set(shown, view.state);
      shown = doc.key;
      view.setState(states.get(doc.key) ?? createState(doc.text, doc.key, doc.python, doc.label));
      states.delete(doc.key);
      // Feillinjen hører til fila som vises nå; effekten for den kan ha kjørt før dokumentet byttet.
      view.dispatch({ effects: settings(doc.python, doc.label) });
      view.dispatch({
        effects: [
          setErrorLine.of(untrack(() => props.errorLine)),
          setErrorWord.of(untrack(() => props.errorWord)),
        ],
      });
    },
  );

  createEffect(
    () => {
      return {
        ready: ready(),
        python: props.document.python,
        label: props.document.label,
        // Leses her, så effekten kjører på nytt når et av valgene endres.
        options: [props.completion.enabled, props.completion.keywords, props.liveCheck, props.wrap],
      };
    },
    ({ ready, python, label }) => {
      if (ready) view?.dispatch({ effects: settings(python, label) });
    },
  );
  createEffect(
    () => ({ ready: ready(), line: props.errorLine, word: props.errorWord }),
    ({ ready, line, word }) => {
      if (ready) view?.dispatch({ effects: [setErrorLine.of(line), setErrorWord.of(word)] });
    },
  );

  return <div class="python-code" ref={host} />;
}
