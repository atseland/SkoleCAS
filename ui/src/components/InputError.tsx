import { Show } from "solid-js";
import type { Failure } from "../api";
import { errorText, t } from "../i18n";
import { makeSlidersLabel, SLIDERS_SHORTCUT, undefinedNames } from "../sliders";

export type SourcedFailure = Failure & { source: string };

/**
 * Feilmelding i elevens ord, med det feilaktige stedet i teksten markert. Kortet er aldri rødt:
 * `fysikk-flate` med et rolig ikon. Gjelder feilen navn som ikke er definert, og `onCreateSliders`
 * er gitt, har den en knapp som sender det samme på nytt med glidere.
 */
export default function InputError(props: {
  error: SourcedFailure;
  id?: string;
  onCreateSliders?: () => void;
}) {
  const names = () => (props.onCreateSliders ? undefinedNames(props.error) : []);
  return (
    <div class="error melding-boks feilkort" role="alert" id={props.id}>
      <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
        <circle cx="12" cy="12" r="9" />
        <path d="M12 7.5v5.5M12 16.5h.01" />
      </svg>
      <div class="feil-innhold">
        <p>{errorText(props.error)}</p>
        <code>
          {props.error.source.slice(0, props.error.start)}
          <mark>{props.error.source.slice(props.error.start, props.error.end) || " "}</mark>
          {props.error.source.slice(props.error.end)}
        </code>
        <Show when={names().length > 0}>
          <p class="feil-handlinger">
            <button
              type="button"
              class="tekstknapp kant chip"
              title={t("algebra.makeSlidersKey")}
              aria-keyshortcuts={SLIDERS_SHORTCUT}
              onClick={() => props.onCreateSliders?.()}
            >
              {makeSlidersLabel(names())}
            </button>{" "}
            <span class="hint">{t("algebra.makeSlidersKey")}</span>
          </p>
        </Show>
      </div>
    </div>
  );
}
