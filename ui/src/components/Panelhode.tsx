// Panelhodet: tittel til venstre, valgfri tilbakepil, og få, rolige handlinger til høyre.
import { Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import { t } from "../i18n";

export default function Panelhode(props: {
  title: string;
  /** Under tittelen, f.eks. formelen Egenskaper gjelder. */
  subtitle?: JSX.Element;
  /** Navnet på panelet pilen går tilbake til; uten dette vises ingen pil. */
  back?: { label: string; onClick: () => void };
  children?: JSX.Element;
}) {
  return (
    <div class={["panelhode", { "med-tilbake": props.back !== undefined }]}>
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
      <Show when={props.subtitle} fallback={<h2>{props.title}</h2>}>
        <div class="panelhode-tekst">
          <h2>{props.title}</h2>
          <div class="panelhode-under">{props.subtitle}</div>
        </div>
      </Show>
      {props.children}
    </div>
  );
}
