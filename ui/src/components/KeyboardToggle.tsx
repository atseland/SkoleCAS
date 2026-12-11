// Ikonknappen «Matematisk tastatur» ved et inntastingsfelt. Tastene tar ikke fokus fra feltet.
import { t } from "../i18n";
import { keyboardOpen, toggleKeyboard } from "../keyboard";
import { ariaBool } from "../aria";

export default function KeyboardToggle() {
  return (
    <button
      type="button"
      class="ikonknapp keyboard-toggle"
      data-keyboard
      aria-pressed={ariaBool(keyboardOpen())}
      aria-label={t("keyboard.toggle")}
      title={t("keyboard.toggle")}
      onPointerDown={(e) => e.preventDefault()}
      onMouseDown={(e) => e.preventDefault()}
      onClick={toggleKeyboard}
    >
      <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
        <rect x="2" y="6" width="20" height="12" rx="2" />
        <path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7.5 14h9" />
      </svg>
    </button>
  );
}
