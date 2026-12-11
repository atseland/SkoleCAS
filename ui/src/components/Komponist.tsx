// Inntastingen nederst i CAS: etikett (med en valgfri knapp til høyre), feltet i mono med ikonknappene Matematisk
// tastatur og Kommandohjelp, og den runde ↑-knappen inne i feltet. Meldinger om inntastingen
// (feil) legges som barn og står over etiketten. Forslag mens du skriver vises av CompletionLayer.
import type { JSX } from "@solidjs/web";
import { openHelp } from "../help";
import { t } from "../i18n";
import KeyboardToggle from "./KeyboardToggle";
import { ariaBool } from "../aria";

export default function Komponist(props: {
  /** Synlig etikett over feltet: «Ny inntasting», «Rad 5». */
  label: string;
  id: string;
  /** Hvilket felt forslagene hentes for. */
  complete: "cas";
  /** Navnet feltet har for skjermleser. */
  name: string;
  placeholder: string;
  value: string;
  onInput: (value: string) => void;
  onSubmit: () => void;
  /** Navnet på sendeknappen, med tasten: «Legg til (Enter)». */
  send: string;
  onKeyDown?: (event: KeyboardEvent) => void;
  onFocus?: () => void;
  inputRef?: (input: HTMLInputElement) => void;
  invalid?: boolean;
  describedBy?: string;
  /** Beskrivelsen skjermleseren leser etter navnet, f.eks. tastene som gjelder. */
  description?: string;
  rowNumber?: number;
  /** Står til høyre for etiketten, f.eks. «Ny deloppgave d)». */
  aside?: JSX.Element;
  children?: JSX.Element;
}) {
  let field!: HTMLInputElement;
  return (
    <div class="komponist">
      {props.children}
      <div class="etikettrad">
        <label class="etikett" for={props.id}>
          {props.label}
        </label>
        {props.aside}
      </div>
      <form
        class="linje"
        onSubmit={(event) => {
          event.preventDefault();
          props.onSubmit();
        }}
      >
        <div class={["inntasting", { "er-feil": props.invalid }]}>
          <input
            ref={(el) => {
              field = el;
              props.inputRef?.(el);
            }}
            id={props.id}
            data-complete={props.complete}
            data-cas-row={props.rowNumber}
            role="combobox"
            aria-autocomplete="list"
            aria-expanded="false"
            aria-controls="completions"
            data-math
            type="text"
            class="field"
            value={props.value}
            onInput={(e) => props.onInput(e.currentTarget.value)}
            onFocus={() => props.onFocus?.()}
            onKeyDown={(e) => props.onKeyDown?.(e)}
            placeholder={props.placeholder}
            aria-label={props.name}
            aria-invalid={ariaBool(props.invalid)}
            aria-describedby={props.describedBy}
            aria-description={props.description}
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
          />
          <KeyboardToggle />
          <button
            type="button"
            class="ikonknapp"
            aria-label={t("help.commandHelp")}
            title={t("help.commandHelp")}
            aria-haspopup="dialog"
            aria-keyshortcuts="F1"
            onPointerDown={(e) => e.preventDefault()}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => void openHelp(field)}
          >
            <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="12" cy="12" r="9" />
              <path d="M9.5 9.2a2.6 2.6 0 1 1 3.6 2.4c-.7.3-1.1.9-1.1 1.6v.6" />
              <path d="M12 17h.01" />
            </svg>
          </button>
          <button type="submit" class="sendknapp" aria-label={props.send} title={props.send}>
            <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M12 19V5M5.5 11.5 12 5l6.5 6.5" />
            </svg>
          </button>
        </div>
      </form>
    </div>
  );
}
