// Dokumentets vinkelenhet, synlig i panelene som regner trigonometri. Et trykk bytter.
import { t } from "../i18n";
import { inDegrees, setDegrees } from "../prefs";
import { fail } from "../state";
import "../styles/angle.css";

export default function AngleBadge() {
  const label = () => t(inDegrees() ? "angle.badge.inDegrees" : "angle.badge.inRadians");
  return (
    <button
      type="button"
      class="angle-badge"
      data-unit={inDegrees() ? "degrees" : "radians"}
      aria-label={label()}
      title={label()}
      onClick={() => void setDegrees(!inDegrees()).catch(fail)}
    >
      {t(inDegrees() ? "angle.badge.degrees" : "angle.badge.radians")}
    </button>
  );
}
