// Angre og gjør om øverst til venstre i grafikkfeltene.
import { t } from "../i18n";
import { documentState, redo, undo } from "../state";
import Icon from "./Icon";

export default function HistoryCorner() {
  return (
    <div class="corner top-left">
      <button
        type="button"
        class="icon-button"
        aria-label={t("graphics.undo")}
        title={t("graphics.undo")}
        disabled={!documentState().canUndo}
        onClick={undo}
      >
        <Icon name="undo" />
      </button>
      <button
        type="button"
        class="icon-button"
        aria-label={t("graphics.redo")}
        title={t("graphics.redo")}
        disabled={!documentState().canRedo}
        onClick={redo}
      >
        <Icon name="redo" />
      </button>
    </div>
  );
}
