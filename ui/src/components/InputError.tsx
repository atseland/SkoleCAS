import { Show } from "solid-js";
import type { Failure } from "../api";
import { errorText, t } from "../i18n";
import { makeSlidersLabel, SLIDERS_SHORTCUT, undefinedNames } from "../sliders";

export type SourcedFailure = Failure & { source: string };

/**
 * Feilmelding med det feilaktige stedet i teksten markert. Gjelder feilen navn som ikke er
 * definert, og `onCreateSliders` er gitt, har den en knapp som sender det samme på nytt med glidere.
 */
export default function InputError(props: {
  error: SourcedFailure;
  id?: string;
  onCreateSliders?: () => void;
}) {
  const names = () => (props.onCreateSliders ? undefinedNames(props.error) : []);
  return (
    <div class="error" role="alert" id={props.id}>
      <p>{errorText(props.error)}</p>
      <code>
        {props.error.source.slice(0, props.error.start)}
        <mark>{props.error.source.slice(props.error.start, props.error.end) || " "}</mark>
        {props.error.source.slice(props.error.end)}
      </code>
      <Show when={names().length > 0}>
        <p>
          <button
            type="button"
            class="chip"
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
  );
}
