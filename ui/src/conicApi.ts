// Kjeglesnitt: kommandoene i crates/skolecas-api/src/conic.rs.
import { call } from "./transport";
import type { ConicInfo } from "./generated/dto";
export type { ConicInfo };

export const conicApi = {
  form: (id: number, general: boolean) => call<boolean>("conic_form", { id, general }),
};
