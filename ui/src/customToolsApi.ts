// Kommandoene for egne verktøy (crates/skolecas-api/src/custom_tools.rs).
import { call } from "./transport";
import type { Done, ToolImport } from "./generated/dto";
import type { ToolPart, CustomTool, Shelves, Candidate, NewTool } from "./generated/dto";
export type { ToolPart, CustomTool, Shelves, Candidate, NewTool };
import type { ToolScope as Scope } from "./generated/dto";
export type { Scope };

export const customToolsApi = {
  list: () => call<Shelves>("customtool_list"),
  candidates: (outputs: number[]) => call<Candidate[]>("customtool_candidates", { outputs }),
  create: (tool: NewTool) => call<Shelves>("customtool_create", { ...tool }),
  update: (
    scope: Scope,
    name: string,
    changes: { newName?: string; help?: string; icon?: string },
  ) => call<Shelves>("customtool_update", { scope, name, ...changes }),
  move: (scope: Scope, name: string, delta: number) =>
    call<Shelves>("customtool_move", { scope, name, delta }),
  copy: (scope: Scope, name: string) => call<Shelves>("customtool_copy", { scope, name }),
  remove: (scope: Scope, name: string) => call<Shelves>("customtool_delete", { scope, name }),
  exportTools: (scope: Scope, names: string[]) => call<Done>("customtool_export", { scope, names }),
  importTools: (scope: Scope) => call<ToolImport>("customtool_import", { scope }),
};
