// Kommandoene for spor, konstruksjonsforklaringen og navngitte perspektiver. Speiler
// crates/skolecas-api/src/{trace,protocol,perspectives}.rs.
import type { ResultLine } from "./api";
import type { LayoutState } from "./prefsApi";
import { call } from "./transport";

export interface TraceInfo {
  keep: boolean;
  /** Objektene som har et spor, og antall steg i det. */
  objects: [number, number][];
}

export const traceApi = {
  info: () => call<TraceInfo>("trace_info"),
  clear: (id: number | null = null) => call<boolean>("trace_clear", { id }),
  keep: (keep: boolean) => call<TraceInfo>("trace_keep", { keep }),
};

export interface ProtocolStep {
  nr: number;
  id: number;
  name: string;
  kind: string;
  definition: string;
  latex: string;
  value: ResultLine | null;
  /** Verktøyet som lager et slikt objekt. */
  icon: string;
  breakpoint: boolean;
  visible: boolean;
}

export interface Protocol {
  steps: ProtocolStep[];
  /** Grafikkfeltet viser konstruksjonen til og med dette steget; `null` viser alt. */
  current: number | null;
}

export const protocolApi = {
  read: () => call<Protocol>("protocol"),
  show: (step: number | null) => call<number | null>("protocol_step", { step }),
  save: (format: "markdown" | "html", language: string) =>
    call<{ done: boolean }>("export_protocol", { format, language }),
};

export interface Perspective {
  name: string;
  layout: LayoutState;
}

export type PerspectiveScope = "document" | "app";

export interface Perspectives {
  document: Perspective[];
  app: Perspective[];
}

export const perspectiveApi = {
  list: () => call<Perspectives>("perspectives"),
  save: (name: string, scope: PerspectiveScope, layout: LayoutState) =>
    call<Perspectives>("perspective_save", { name, scope, layout }),
  delete: (name: string, scope: PerspectiveScope) =>
    call<Perspectives>("perspective_delete", { name, scope }),
};
