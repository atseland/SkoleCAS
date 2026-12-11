// Navneforslag i editoren, uten støy (se docs/ui-forslag.md):
// - kommer etter en pause og først fra to tegn, aldri i tekst, kommentarer eller etter tall
// - etter punktum bare for importerte moduler (`np.lin` gir linspace, også rett etter punktumet);
//   ukjente objekter (`liste.app`) får ingen forslag. Listene lastes først når de trengs.
// - Tab velger, Enter gir alltid ny linje, Escape lukker til neste ord, Ctrl+Space ber om listen
// - elevens egne navn først, så innebygde funksjoner og nøkkelord; høyst seks forslag
// - aldri kodemaler: CodeMirrors Python-forslag (med maler for def, for, while …) brukes ikke
import {
  acceptCompletion,
  autocompletion,
  closeCompletion,
  type Completion,
  type CompletionContext,
  type CompletionResult,
  completionStatus,
  moveCompletionSelection,
  startCompletion,
} from "@codemirror/autocomplete";
import { localCompletionSource } from "@codemirror/lang-python";
import { ensureSyntaxTree, syntaxTree } from "@codemirror/language";
import { type Extension, MapMode, Prec, StateEffect, StateField } from "@codemirror/state";
import { type Command, keymap } from "@codemirror/view";
import { importsIn } from "./pythonImports";

export interface CompletionSettings {
  enabled: boolean;
  /** Nøkkelord (for, while, def …) blant forslagene. Didaktisk valg som tas senere. */
  keywords: boolean;
}

const KEYWORDS = [
  "and",
  "as",
  "assert",
  "break",
  "class",
  "continue",
  "def",
  "del",
  "elif",
  "else",
  "except",
  "False",
  "finally",
  "for",
  "from",
  "global",
  "if",
  "import",
  "in",
  "is",
  "lambda",
  "None",
  "nonlocal",
  "not",
  "or",
  "pass",
  "raise",
  "return",
  "True",
  "try",
  "while",
  "with",
  "yield",
];

/** Innebygde funksjoner elever bruker. Unntakstyper og dunder-navn er utelatt for å holde listen kort. */
const BUILTINS = [
  "abs",
  "all",
  "any",
  "bool",
  "chr",
  "dict",
  "divmod",
  "enumerate",
  "filter",
  "float",
  "format",
  "help",
  "input",
  "int",
  "isinstance",
  "len",
  "list",
  "map",
  "max",
  "min",
  "open",
  "ord",
  "pow",
  "print",
  "range",
  "reversed",
  "round",
  "set",
  "sorted",
  "str",
  "sum",
  "tuple",
  "type",
  "zip",
];

/** Bokstaver i Python-navn, også æøå. */
const NAME = /[A-Za-z_À-ɏ][\wÀ-ɏ]*$/;
const NAME_CHARS = /^[\wÀ-ɏ]*$/;
const SKIP_NODES = new Set(["String", "FormatString", "Comment"]);
/** `np.random.` rett før ordet; ikke når det står noe foran (`liste[0].`, `x.np.`) eller tall (`2.`). */
const MEMBER_OF = /(?:^|[^\w.)\]À-ɏ])([A-Za-z_À-ɏ][\wÀ-ɏ]*(?:\.[A-Za-z_À-ɏ][\wÀ-ɏ]*)*)\.$/;

let modules: Promise<typeof import("./pythonModules")> | null = null;

/** Ordet eleven avviste med Escape; forslagene kommer ikke tilbake før et nytt ord. */
const dismiss = StateEffect.define<number>();
const dismissed = StateField.define<number>({
  create: () => -1,
  update(value, tr) {
    for (const effect of tr.effects) if (effect.is(dismiss)) return effect.value;
    if (value < 0 || (!tr.docChanged && !tr.selection)) return value;
    // Gjelder bare så lenge markøren står i det samme ordet.
    const start = tr.changes.mapPos(value, -1, MapMode.TrackDel);
    if (start === null) return -1;
    const head = tr.state.selection.main.head;
    return head >= start && NAME_CHARS.test(tr.state.sliceDoc(start, head)) ? start : -1;
  },
});

function source(settings: CompletionSettings) {
  return async (context: CompletionContext): Promise<CompletionResult | null> => {
    const word = context.matchBefore(NAME);
    const from = word?.from ?? context.pos;
    if (!context.explicit && context.state.field(dismissed, false) === from) return null;
    const node = syntaxTree(context.state).resolveInner(context.pos, -1);
    for (let n: typeof node | null = node; n; n = n.parent) if (SKIP_NODES.has(n.name)) return null;
    const before = context.state.sliceDoc(Math.max(0, from - 1), from);
    if (before === ".") return members(context, from);
    if (!word)
      return context.explicit
        ? { from, options: everything(settings), validFor: NAME_CHARS }
        : null;
    if (!context.explicit && word.text.length < 2) return null;
    if (/\d/.test(before)) return null; // 2e…

    const local = ((await localCompletionSource(context))?.options ?? []).map((o) => ({
      ...o,
      boost: 2,
    }));
    const seen = new Set(local.map((o) => o.label));
    const options = [...local, ...everything(settings).filter((o) => !seen.has(o.label))].filter(
      (o) => o.label !== word.text,
    );
    return options.length ? { from: word.from, options, validFor: NAME_CHARS } : null;
  };
}

/** Navnene i en importert modul etter `alias.`; null for alt annet. */
async function members(context: CompletionContext, from: number): Promise<CompletionResult | null> {
  const line = context.state.doc.lineAt(from);
  const chain = MEMBER_OF.exec(context.state.sliceDoc(line.from, from));
  if (!chain) return null;
  const [first, ...rest] = chain[1].split(".");
  const tree =
    ensureSyntaxTree(context.state, context.state.doc.length, 50) ?? syntaxTree(context.state);
  const module = importsIn(tree, (a, b) => context.state.sliceDoc(a, b)).get(first);
  if (!module) return null;
  const options = (await (modules ??= import("./pythonModules"))).membersOf(
    [module, ...rest].join("."),
  );
  return options ? { from, options, validFor: NAME_CHARS } : null;
}

function everything(settings: CompletionSettings): Completion[] {
  const builtins = BUILTINS.map((label) => ({ label, type: "function", boost: 1 }));
  const keywords = settings.keywords ? KEYWORDS.map((label) => ({ label, type: "keyword" })) : [];
  return [...builtins, ...keywords];
}

const escape: Command = (view) => {
  if (completionStatus(view.state) === null) return false;
  const word = view.state.sliceDoc(0, view.state.selection.main.head).match(NAME);
  closeCompletion(view);
  // Uten ord (rett etter `np.`) gjelder avvisningen fra markøren.
  view.dispatch({
    effects: dismiss.of(view.state.selection.main.head - (word ? word[0].length : 0)),
  });
  return true;
};

export function completion(settings: CompletionSettings): Extension {
  if (!settings.enabled) return [];
  return [
    dismissed,
    autocompletion({
      override: [source(settings)],
      activateOnTyping: true,
      activateOnTypingDelay: 200,
      maxRenderedOptions: 6,
      icons: false,
      defaultKeymap: false,
      closeOnBlur: true,
    }),
    // Foran resten av tastene, så Tab velger forslaget i stedet for å rykke inn.
    Prec.highest(
      keymap.of([
        { key: "Ctrl-Space", run: startCompletion },
        { key: "Escape", run: escape },
        { key: "ArrowDown", run: moveCompletionSelection(true) },
        { key: "ArrowUp", run: moveCompletionSelection(false) },
        { key: "PageDown", run: moveCompletionSelection(true, "page") },
        { key: "PageUp", run: moveCompletionSelection(false, "page") },
        { key: "Tab", run: acceptCompletion },
      ]),
    ),
  ];
}
