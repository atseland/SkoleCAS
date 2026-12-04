// Kommandoene for spor, konstruksjonsforklaringen og navngitte perspektiver
// (crates/skolecas-api/src/{trace,protocol,perspectives}.rs).
import type { LayoutState } from "./prefsApi";
import { call } from "./transport";
import type {
  TraceInfo,
  ProtocolStep,
  Protocol,
  Perspective,
  PerspectiveScope,
  Perspectives,
  ProtocolFormat,
  Done,
} from "./generated/dto";
export type { TraceInfo, ProtocolStep, Protocol, Perspective, PerspectiveScope, Perspectives };

export const traceApi = {
  info: () => call<TraceInfo>("trace_info"),
  clear: (id: number | null = null) => call<boolean>("trace_clear", { id }),
  keep: (keep: boolean) => call<TraceInfo>("trace_keep", { keep }),
};

export const protocolApi = {
  read: () => call<Protocol>("protocol"),
  show: (step: number | null) => call<number | null>("protocol_step", { step }),
  save: (format: ProtocolFormat, language: string) =>
    call<Done>("export_protocol", { format, language }),
};

export const perspectiveApi = {
  list: () => call<Perspectives>("perspectives"),
  save: (name: string, scope: PerspectiveScope, layout: LayoutState) =>
    call<Perspectives>("perspective_save", { name, scope, layout }),
  delete: (name: string, scope: PerspectiveScope) =>
    call<Perspectives>("perspective_delete", { name, scope }),
};
