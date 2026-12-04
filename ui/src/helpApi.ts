// Speiler DTO-ene i crates/skolecas-api/src/commands_help.rs.
import type { ObjectKind } from "./api";
import type { Language } from "./i18n";
import { call } from "./transport";

export type Field = "algebra" | "cas" | "calculator" | "sheet";

export type Category =
  | "algebra"
  | "functions"
  | "geometry"
  | "space"
  | "statistics"
  | "probability"
  | "sheet"
  | "cas"
  | "lists"
  | "text";

export const CATEGORIES: Category[] = [
  "algebra",
  "functions",
  "geometry",
  "space",
  "statistics",
  "probability",
  "sheet",
  "cas",
  "lists",
  "text",
];

/** Plasser er i UTF-16-enheter, som i `string`. */
export type Range = [number, number];

export interface Suggestion {
  id: string;
  kind: "command" | "function" | "constant" | "object" | "tool";
  label: string;
  description: string;
  insert: string;
  placeholders: Range[];
  caret: number;
  objectKind: ObjectKind | null;
}

export interface SignatureHint {
  name: string;
  label: string;
  params: Range[];
  active: number;
  description: string;
  others: number;
}

export interface Completion {
  from: number;
  to: number;
  suggestions: Suggestion[];
  signature: SignatureHint | null;
}

export interface CompletionContext {
  field: Field;
  language: Language;
  recent: string[];
  force: boolean;
}

export interface Example {
  index: number;
  line: string;
  setup: string[];
  fields: Field[];
}

export interface Help {
  id: string;
  name: string;
  aliases: string[];
  category: Category;
  description: string;
  signatures: { label: string; fields: Field[] }[];
  examples: Example[];
}

export interface HelpItem {
  id: string;
  name: string;
  category: Category;
  description: string;
  /** En del av listen utenom kategoriene: «Mye brukt» øverst, konstantene til slutt. */
  group?: "common" | "constants";
}

export interface PreparedExample {
  line: string;
  field: Field;
  added: string[];
}

export const helpApi = {
  complete: (text: string, caret: number, context: CompletionContext) =>
    call<Completion>("help_complete", { text, caret, context }),
  command: (name: string, language: Language) => call<Help[]>("help_command", { name, language }),
  list: (query: string, category: Category | null, language: Language) =>
    call<HelpItem[]>("help_list", { query, category, language }),
  commandAt: (text: string, caret: number) =>
    call<{ name: string } | null>("help_command_at", { text, caret }),
  example: (id: string, index: number, field: Field, language: Language) =>
    call<PreparedExample>("help_example", { id, index, field, language }),
};
