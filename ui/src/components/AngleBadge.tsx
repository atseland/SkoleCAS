// Vinkelenheten velges i Innstillinger → Regning. Merket vises bare når den ikke er standard
// (Grader), så panelhodet er rent i vanlig bruk. Et trykk bytter tilbake til radianer.
import { Show } from "solid-js";
import { t } from "../i18n";
import { inDegrees, setDegrees } from "../prefs";
import { fail } from "../state";
import "../styles/angle.css";

export default function AngleBadge() {
  return (
    <Show when={inDegrees()}>
      <button
        type="button"
        class="angle-badge"
        data-unit="degrees"
        aria-label={t("angle.badge.inDegrees")}
        title={t("angle.badge.inDegrees")}
        onClick={() => void setDegrees(false).catch(fail)}
      >
        {t("angle.badge.degrees")}
      </button>
    </Show>
  );
}
