// --- custom tools --- Speiler DTO-ene i crates/skolecas-api/src/custom_tools.rs.
import type { ObjectKind } from "./api";
import { call } from "./transport";

export type Scope = "document" | "library";

export interface ToolPart {
  name: string;
  kind: ObjectKind;
}

export interface CustomTool {
  name: string;
  help: string;
  icon: string;
  inputs: ToolPart[];
  outputs: ToolPart[];
  /** `Navn(A, B)`. */
  signature: string;
}

export interface Shelves {
  document: CustomTool[];
  library: CustomTool[];
  libraryHidden: boolean;
}

export interface Candidate {
  id: number;
  name: string;
  kind: ObjectKind;
  free: boolean;
  proposed: boolean;
}

export interface NewTool {
  name: string;
  help: string;
  icon: string;
  inputs: number[];
  outputs: number[];
  library: boolean;
}

export const customToolsApi = {
  list: () => call<Shelves>("customtool_list"),
  candidates: (outputs: number[]) => call<Candidate[]>("customtool_candidates", { outputs }),
  create: (tool: NewTool) => call<Shelves>("customtool_create", { ...tool }),
  update: (scope: Scope, name: string, changes: { newName?: string; help?: string; icon?: string }) =>
    call<Shelves>("customtool_update", { scope, name, ...changes }),
  move: (scope: Scope, name: string, delta: number) =>
    call<Shelves>("customtool_move", { scope, name, delta }),
  copy: (scope: Scope, name: string) => call<Shelves>("customtool_copy", { scope, name }),
  remove: (scope: Scope, name: string) => call<Shelves>("customtool_delete", { scope, name }),
  exportTools: (scope: Scope, names: string[]) =>
    call<{ done: boolean }>("customtool_export", { scope, names }),
  importTools: (scope: Scope) =>
    call<{ done: boolean; added?: string[]; skipped?: number }>("customtool_import", { scope }),
};
