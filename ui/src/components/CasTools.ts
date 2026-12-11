// Det CAS-panelet gjør når verktøyene i grafikken virker inn på loggen. Selve verktøykolonnen i
// CAS-fanen tegnes av GraphicsView (samme verktøysett som Geometri, se `groupsOf` i
// geometryTools.ts); det verktøyene lager, blir rader i motoren. Her
// står bare panelets side: verktøy som åpner noe i panelet (som «Sett inn»), fanges opp. At
// utkastet flyttes forbi nye figurrader, gjør CasController (`rowShift`). Nye verktøy som skal
// virke på loggen, festes her.
import { onSettled } from "solid-js";
import { onToolAction } from "../geometryTools";
import { type CasCtx } from "./CasController";

/** Kalles én gang i `CasPanel`, under panelets eier. */
export function useCasTools(ctx: CasCtx) {
  // Verktøyet «Sett inn» i verktøylista åpner dialogen for den valgte raden (i handlingen som
  // velger verktøyet, ikke i en effekt som ser at det er valgt).
  onSettled(() => onToolAction("substitute", () => ctx.setSubstituting(ctx.current())));
}
