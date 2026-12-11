// Merknadene om hvordan et punkt er funnet: topp- eller bunnpunkt, numerisk søk i et intervall,
// ufullstendig søk og avrundede verdier. Delt av Utforsk og CAS-raden som eier objektet.
import { Show } from "solid-js";
import { type ObjectDto } from "../api";
import { t } from "../i18n";

export function ExtremumNote(props: { object: ObjectDto }) {
  return (
    <Show when={props.object.extremum}>
      {(kind) => <p class="search-note">{t(`row.extremum.${kind()}`)}</p>}
    </Show>
  );
}

export default function SearchNotes(props: { object: ObjectDto }) {
  return (
    <>
      <Show when={props.object.searched}>
        {(range) => (
          <p class="search-note">{t("search.limited", { from: range()[0], to: range()[1] })}</p>
        )}
      </Show>
      <Show when={props.object.incomplete}>
        <p class="search-note">{t("search.incomplete")}</p>
      </Show>
      <Show when={props.object.approximate}>
        <p class="search-note">{t("search.approximate")}</p>
      </Show>
    </>
  );
}
