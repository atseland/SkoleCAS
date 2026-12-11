// CAS-visningen: nummererte rader med hver sin inntasting og sitt svar. `$n` følger svaret på rad
// n, `#n` kopierer det. Alt regnes ut i Rust.
//
// Delene: CasController (tilstand og handlinger), CasLog og CasRow (loggen og én rad), CasComposer
// (inntastingen nederst), CasNextSteps («Neste steg»), CasTools (verktøyenes virkning på loggen) og
// CasRowExtras (innfestingspunkter for radfunksjoner). Her settes de sammen, med menyene og
// dialogen til slutt.
import { Show } from "solid-js";
import { t } from "../i18n";
import "../styles/cas.css";
import ContextMenu from "./ContextMenu";
import SubstituteDialog from "./CasSubstituteDialog";
import CasLog from "./CasLog";
import CasComposer from "./CasComposer";
import { createCasController } from "./CasController";
import { useCasTools } from "./CasTools";
import { useCasRowExtras } from "./CasRowExtras";

export default function CasPanel() {
  const ctx = createCasController();
  useCasTools(ctx);
  useCasRowExtras(ctx);

  return (
    <div class="panel-body cas-panel">
      <CasLog ctx={ctx} />
      <CasComposer ctx={ctx} />
      <Show when={ctx.more()}>
        {(at) => (
          <ContextMenu
            x={at().x}
            y={at().y}
            label={t("cas.more")}
            items={ctx.moreItems(at().row)}
            returnFocus={at().opener}
            onClose={() => ctx.setMore(undefined)}
          />
        )}
      </Show>
      <Show when={ctx.reading()}>
        {(at) => (
          <ContextMenu
            x={at().x}
            y={at().y}
            label={t("cas.tag.menu")}
            items={ctx.readingItems(at().row)}
            returnFocus={at().opener}
            onClose={() => ctx.setReading(undefined)}
          />
        )}
      </Show>
      <Show when={ctx.substituting()}>
        <SubstituteDialog
          onApply={ctx.substitute}
          onCancel={() => ctx.setSubstituting(undefined)}
        />
      </Show>
    </div>
  );
}
