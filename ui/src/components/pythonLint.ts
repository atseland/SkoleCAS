// Sanntidssjekk med Ruff (WASM), etter docs/ui-forslag.md:
// - bare reelle feil: syntaksfeil, ukjente navn, break/continue/return på feil sted, `is` mot tall/tekst
// - etter 1 s pause, og aldri på linjen markøren står i (eleven skriver der)
// - norsk tekst når vi kjenner feilen, og Ruffs egen melding alltid med i parentes
// - F8 går til neste merknad og leser den opp
// Ruff (ca. 10 MB) lastes først når sjekken trengs, så oppstarten ikke venter på den.
import { type Diagnostic, forEachDiagnostic, linter } from "@codemirror/lint";
import type { EditorState, Extension } from "@codemirror/state";
import { EditorSelection } from "@codemirror/state";
import { type Command, EditorView, keymap } from "@codemirror/view";
import { t } from "../i18n";

type Ruff = typeof import("@astral-sh/ruff-wasm-web");
interface RuffDiagnostic {
  code: string | null;
  message: string;
  start_location: { row: number; column: number };
  end_location: { row: number; column: number };
}

/** Reglene som bare gir reelle feil. Stil og ubrukte importer er bevisst utelatt. */
const RULES = ["F821", "F822", "F823", "F701", "F702", "F704", "F706", "F707", "F632", "PLE"];
const PAUSE_MS = 1000;

let workspace: Promise<{ check(code: string): RuffDiagnostic[] } | null> | undefined;

function loadRuff() {
  workspace ??= (async () => {
    try {
      const [ruff, wasm]: [Ruff, { default: string }] = await Promise.all([
        import("@astral-sh/ruff-wasm-web"),
        import("@astral-sh/ruff-wasm-web/ruff_wasm_bg.wasm?url"),
      ]);
      await ruff.default({ module_or_path: wasm.default });
      return new ruff.Workspace(
        { "line-length": 1000, lint: { select: RULES } },
        ruff.PositionEncoding.Utf16,
      );
    } catch (error) {
      // Uten Ruff virker alt annet som før; feilen kommer når koden kjøres.
      console.warn("Ruff kunne ikke lastes:", error);
      return null;
    }
  })();
  return workspace;
}

/** Ruffs melding på norsk når vi kjenner den. Originalen står alltid med. */
function explain(d: RuffDiagnostic): string {
  const name = d.message.match(/`([^`]+)`/)?.[1] ?? "";
  let title: string | null = null;
  switch (d.code) {
    case "F821":
    case "F822":
      title = t("python.err.name", { name });
      break;
    case "F823":
      title = t("python.lint.beforeAssign", { name });
      break;
    case "F701":
    case "F702":
      title = t("python.lint.outsideLoop", { word: d.code === "F701" ? "break" : "continue" });
      break;
    case "F706":
      title = t("python.lint.outsideFunction", { word: "return" });
      break;
    case "F704":
      title = t("python.lint.outsideFunction", { word: "yield" });
      break;
    case "F632":
      title = t("python.err.compare");
      break;
    case "invalid-syntax":
      if (/^Expected `:`/.test(d.message)) title = t("python.err.colon");
      else if (/^Expected `[)\]}]`|unexpected EOF/i.test(d.message))
        title = t("python.err.unclosed");
      else if (/missing closing quote|unterminated string/i.test(d.message))
        title = t("python.err.string");
      else if (/^Unexpected indentation/i.test(d.message)) title = t("python.err.indentUnexpected");
      else if (/^Expected an indented block/i.test(d.message))
        title = t("python.err.indentExpected");
      else title = t("python.lint.syntax");
      break;
    // Andre koder, og meldinger uten kode, har ingen norsk tekst: Ruffs egen melding står alene.
    case null:
    default:
      break;
  }
  return title ? `${title} (${d.message})` : d.message;
}

function position(state: EditorState, at: { row: number; column: number }) {
  if (at.row > state.doc.lines) return state.doc.length;
  const line = state.doc.line(Math.max(at.row, 1));
  return Math.min(line.from + Math.max(at.column - 1, 0), line.to);
}

async function check(view: EditorView): Promise<readonly Diagnostic[]> {
  const ruff = await loadRuff();
  if (!ruff) return [];
  const state = view.state;
  const cursorLine = state.doc.lineAt(state.selection.main.head).number;
  const found: Diagnostic[] = [];
  for (const d of ruff.check(state.doc.toString())) {
    let from = position(state, d.start_location);
    let to = position(state, d.end_location);
    // Feil som strekker seg til linjen under (for eksempel «mangler kolon»), hører til linjen de begynner på.
    if (state.doc.lineAt(to).number !== state.doc.lineAt(from).number)
      to = state.doc.lineAt(from).to;
    if (to === from) {
      if (from > state.doc.lineAt(from).from) from -= 1;
      else to = Math.min(from + 1, state.doc.lineAt(from).to);
    }
    if (state.doc.lineAt(from).number === cursorLine) continue;
    found.push({ from, to, severity: "error", source: "Ruff", message: explain(d) });
  }
  return found;
}

/** F8: neste merknad etter markøren (rundt til starten), med opplesing. */
function nextNote(announce: (text: string) => void): Command {
  return (view) => {
    const notes: { from: number; message: string }[] = [];
    forEachDiagnostic(view.state, (d, from) => notes.push({ from, message: d.message }));
    if (notes.length === 0) {
      announce(t("python.lint.none"));
      return true;
    }
    notes.sort((a, b) => a.from - b.from);
    const head = view.state.selection.main.head;
    const next = notes.find((n) => n.from > head) ?? notes[0];
    view.dispatch({
      selection: EditorSelection.cursor(next.from),
      effects: EditorView.scrollIntoView(next.from, { y: "center" }),
    });
    announce(
      t("python.lint.at", { line: view.state.doc.lineAt(next.from).number, message: next.message }),
    );
    return true;
  };
}

export function liveCheck(enabled: boolean, announce: (text: string) => void): Extension {
  if (!enabled) return [];
  void loadRuff();
  return [
    linter(check, {
      delay: PAUSE_MS,
      // Markøren flyttes til en annen linje: merknaden på linjen eleven forlot, kan vises.
      needsRefresh: (update) =>
        update.selectionSet &&
        update.startState.doc.lineAt(update.startState.selection.main.head).number !==
          update.state.doc.lineAt(update.state.selection.main.head).number,
    }),
    keymap.of([{ key: "F8", run: nextNote(announce) }]),
  ];
}
