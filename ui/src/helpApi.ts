// Kommandoene for hjelp og autoforslag (crates/skolecas-api/src/commands_help.rs). Plasser i
// tekster er i UTF-16-enheter, som i `string`.
import type { Language } from "./i18n";
import { call } from "./transport";
import { CATEGORIES } from "./generated/dto";
import type {
  Category,
  CommandAt,
  Completion,
  CompletionContext,
  CompletionSuggestion as Suggestion,
  Example,
  Field,
  Help,
  HelpItem,
  PreparedExample,
  SignatureHint,
} from "./generated/dto";
export { CATEGORIES };
export type {
  Category,
  Completion,
  CompletionContext,
  Example,
  Field,
  Help,
  HelpItem,
  PreparedExample,
  SignatureHint,
  Suggestion,
};

export const helpApi = {
  complete: (text: string, caret: number, context: CompletionContext) =>
    call<Completion>("help_complete", { text, caret, context }),
  command: (name: string, language: Language) => call<Help[]>("help_command", { name, language }),
  list: (query: string, category: Category | null, language: Language) =>
    call<HelpItem[]>("help_list", { query, category, language }),
  commandAt: (text: string, caret: number) =>
    call<CommandAt | null>("help_command_at", { text, caret }),
  example: (id: string, index: number, field: Field, language: Language) =>
    call<PreparedExample>("help_example", { id, index, field, language }),
};
