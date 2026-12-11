// Verdien som skal settes inn for en variabel i en CAS-rad.
import { createSignal } from "solid-js";
import { t } from "../i18n";
import Dialog from "./Dialog";

export default function CasSubstituteDialog(props: {
  onApply: (variable: string, value: string) => void;
  onCancel: () => void;
}) {
  const [variable, setVariable] = createSignal("x");
  const [value, setValue] = createSignal("");
  let field!: HTMLInputElement;

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (variable().trim() === "" || value().trim() === "") return field.focus();
    props.onApply(variable().trim(), value().trim());
  }

  return (
    <Dialog title={t("cas.substitute.title")} onCancel={props.onCancel}>
      <form class="cas-substitute" onSubmit={submit}>
        <label>
          {t("cas.substitute.variable")}
          <input
            type="text"
            class="field"
            value={variable()}
            onInput={(e) => setVariable(e.currentTarget.value)}
            autocomplete="off"
            spellcheck="false"
          />
        </label>
        <label>
          {t("cas.substitute.value")}
          <input
            ref={field}
            type="text"
            class="field"
            autofocus
            value={value()}
            onInput={(e) => setValue(e.currentTarget.value)}
            autocomplete="off"
            spellcheck="false"
          />
        </label>
        <div class="actions">
          <button type="button" onClick={() => props.onCancel()}>
            {t("common.cancel")}
          </button>
          <button type="submit" class="primary">
            {t("common.ok")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
