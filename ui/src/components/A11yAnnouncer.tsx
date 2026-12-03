// Den ene, rolige kunngjøringsflaten for resultater, og hopplenken til inntastingen.
import { announcement } from "../a11y";
import { t } from "../i18n";

export default function A11yAnnouncer() {
  return (
    <div class="visually-hidden" role="status" aria-live="polite" data-announcer>
      {announcement()}
    </div>
  );
}

/** Feltene brukeren oftest vil til, i den rekkefølgen de foretrekkes. */
const TARGETS = [
  ".panel-algebra .input-row input",
  ".panel-cas .cas-rows li:last-child input",
  ".panel-calculator input[type=text]",
  ".sheet-formula",
  ".panel-probability select, .panel-probability input",
  ".panel-body input, .panel-body button",
  ".workspace canvas",
];

export function mainInput(): HTMLElement | null {
  for (const selector of TARGETS) {
    const found = document.querySelector<HTMLElement>(selector);
    if (found) return found;
  }
  return null;
}

export function SkipLink() {
  return (
    <a
      class="skip-link"
      href="#workspace"
      onClick={(event) => {
        event.preventDefault();
        mainInput()?.focus();
      }}
    >
      {t("a11y.skip")}
    </a>
  );
}
