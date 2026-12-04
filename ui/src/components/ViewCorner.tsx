// Hjem og zoom nederst til høyre i grafikkfeltene.
import type { JSX } from "solid-js";
import { t } from "../i18n";
import Icon from "./Icon";

export default function ViewCorner(props: {
  onHome: () => void;
  onZoomIn: () => void;
  onZoomOut: () => void;
  /** Knappene visningen har i tillegg, mellom hjem og zoom. */
  children?: JSX.Element;
}) {
  return (
    <div class="corner bottom-right">
      <button
        type="button"
        class="icon-button"
        aria-label={t("graphics.home")}
        title={t("graphics.home")}
        onClick={() => props.onHome()}
      >
        <Icon name="home" />
      </button>
      {props.children}
      <button
        type="button"
        class="icon-button"
        aria-label={t("graphics.zoomIn")}
        title={t("graphics.zoomIn")}
        onClick={() => props.onZoomIn()}
      >
        <Icon name="plus" />
      </button>
      <button
        type="button"
        class="icon-button"
        aria-label={t("graphics.zoomOut")}
        title={t("graphics.zoomOut")}
        onClick={() => props.onZoomOut()}
      >
        <Icon name="minus" />
      </button>
    </div>
  );
}
