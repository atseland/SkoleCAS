// Panelhodet: tittel til venstre, valgfri tilbakepil, og få, rolige handlinger til høyre.
import { Show, type JSX } from "solid-js";
import { t } from "../i18n";

export default function Panelhode(props: {
  title: string;
  /** Navnet på panelet pilen går tilbake til; uten dette vises ingen pil. */
  back?: { label: string; onClick: () => void };
  children?: JSX.Element;
}) {
  return (
    <div class="panelhode" classList={{ "med-tilbake": props.back !== undefined }}>
      <Show when={props.back}>
        {(back) => (
          <button
            type="button"
            class="ikonknapp"
            aria-label={t("panel.backTo", { name: back().label })}
            title={t("panel.backTo", { name: back().label })}
            onClick={back().onClick}
          >
            <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M19 12H5M11 6l-6 6 6 6" />
            </svg>
          </button>
        )}
      </Show>
      <h2>{props.title}</h2>
      {props.children}
    </div>
  );
}
