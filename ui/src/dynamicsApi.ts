// Kommandoene for spor, konstruksjonsforklaringen og navngitte perspektiver. Speiler
// crates/skolecas-api/src/{trace,protocol,perspectives}.rs.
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
