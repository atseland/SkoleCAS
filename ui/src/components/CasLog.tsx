// Loggen i CAS-flaten: den nummererte lista med lagrede rader (én `CasRow` per rad) og
// tastehjelpen som inntastingen nederst viser til.
import { For } from "solid-js";
import { t } from "../i18n";
import { casRows } from "../state";
import CasRow from "./CasRow";
import { type CasCtx } from "./CasController";

export default function CasLog(props: { ctx: CasCtx }) {
  return (
    <>
      <ol ref={props.ctx.setList} class="cas-rows liste" aria-label={t("cas.rows")}>
        {/* Index, ikke For: feltene beholder fokus når radene endres. */}
        <For keyed={false} each={casRows()}>
          {(slot, index) => <CasRow ctx={props.ctx} slot={slot} index={index} />}
        </For>
      </ol>
      <p id="cas-keys" class="cas-keys visually-hidden">
        {t("cas.keys")} · {t("cas.keys.solve")}
      </p>
    </>
  );
}
