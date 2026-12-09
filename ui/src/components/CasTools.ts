// Det CAS-panelet gjør når verktøyene i grafikken virker inn på loggen. Selve verktøykolonnen i
// CAS-fanen tegnes av GraphicsView (samme verktøysett som Geometri, se `groupsOf` i
// geometryTools.ts); det verktøyene lager, blir rader i motoren. Her
// står bare panelets side: utkastet flyttes forbi nye figurrader, og verktøy som åpner noe i
// panelet (som «Sett inn»), fanges opp. Nye verktøy som skal virke på loggen, festes her.
import { createEffect, on } from "solid-js";
import { setTool, tool } from "../layout";
import { type CasCtx } from "./CasController";

/** Kalles én gang i `CasPanel`, under panelets eier. */
export function useCasTools(ctx: CasCtx) {
  // Lager et verktøy i grafikken nye rader, flyttes utkastet på den tomme raden nederst ned
  // forbi dem, så det ikke står over (og senere erstatter) figurraden. Egne utregninger
  // (`evaluating`) styrer utkastene selv.
  createEffect(
    on(
      ctx.count,
      (now, before) => {
        if (before === undefined || now <= before || ctx.evaluating() > 0) return;
        const pending = ctx.drafts()[before + 1];
        if (pending === undefined) return;
        ctx.setDrafts((all) => {
          const rest = { ...all, [now + 1]: pending };
          delete rest[before + 1];
          return rest;
        });
        if (ctx.active() === before + 1) ctx.setActive(now + 1);
      },
      { defer: true },
    ),
  );

  // Verktøyet «Sett inn» i verktøylista åpner dialogen for den valgte raden.
  createEffect(() => {
    if (tool() !== "substitute") return;
    setTool("move");
    ctx.setSubstituting(ctx.current());
  });
}
