// Innfestingspunktene for radfunksjoner i CAS-loggen (bølge 1R: glider i raden, egenskaper, gi nytt
// navn, dupliser, analyse, verditabell). Alt her er tomt i dag og gir ingen DOM. Nye funksjoner
// legges i egne `CasRow*`-filer og kobles inn her, så CasRow og CasController står urørt.
import { type Accessor } from "solid-js";
import { type CasRow as CasRowDto } from "../api";
import { type CasCtx } from "./CasController";
import { type MenuItem } from "./ContextMenu";

export type CasRowSlotProps = {
  ctx: CasCtx;
  /** Radnummeret (1, 2, …). */
  row: number;
  /** Den lagrede raden fra motoren. */
  slot: Accessor<CasRowDto>;
};

/**
 * Under svaret i en lagret rad, før «Neste steg»-knappene (f.eks. en glider som kan dras, eller
 * en verditabell). Vises bare når raden ikke er redigert.
 */
export function CasRowBelow(_props: CasRowSlotProps) {
  return undefined;
}

/** Knapper i høyre kolonne på en lagret rad, før Slett (f.eks. egenskaper). */
export function CasRowSide(_props: CasRowSlotProps) {
  return undefined;
}

/**
 * Ekstra valg i radens meny («Flere» under raden), før Slett. `row` kan være inntastingen nederst
 * (`row > ctx.count()`), som ikke er lagret.
 */
export function casRowMenuItems(_ctx: CasCtx, _row: number): MenuItem[] {
  return [];
}
