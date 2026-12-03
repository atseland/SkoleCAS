// Kjeglesnitt: kommandoene i crates/skolecas-api/src/conic.rs.
import { call } from "./transport";

export interface ConicInfo {
  subtype: "circle" | "ellipse" | "hyperbola" | "parabola" | "degenerate";
  /** Likningen vises på generell form i stedet for standardform. */
  general: boolean;
}

export const conicApi = {
  form: (id: number, general: boolean) => call<boolean>("conic_form", { id, general }),
};
