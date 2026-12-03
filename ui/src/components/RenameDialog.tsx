// Nytt navn på ett objekt, uten resten av egenskapene.
import { createSignal, Show } from "solid-js";
import { errorText, t } from "../i18n";
import { prefsApi } from "../prefsApi";
import { change, objects } from "../state";
import Dialog from "./Dialog";
import Formula from "./Formula";

export default function RenameDialog(props: { id: number; onClose: () => void }) {
  const object = objects().find((o) => o.id === props.id);
  const before = object?.name ?? "";
  const [name, setName] = createSignal(before);
  const [problem, setProblem] = createSignal<string>();

  async function apply(event: SubmitEvent) {
    event.preventDefault();
    const next = name().trim();
    if (next === before) return props.onClose();
    const result = await change(prefsApi.setProps([props.id], { name: next }));
    if (!result) return;
    if (result.status === "error") setProblem(errorText(result.error));
    else props.onClose();
  }

  return (
    <Dialog
      title={t("rename.title", { name: before })}
      subtitle={object && <Formula latex={object.latex} text={object.text} />}
      onCancel={props.onClose}
    >
      <form onSubmit={apply}>
        <label class="field-row">
          <span>{t("props.name")}</span>
          <input
            ref={(input) => queueMicrotask(() => input.select())}
            type="text"
            class="field"
            required
            value={name()}
            aria-invalid={problem() !== undefined}
            aria-describedby={problem() ? "rename-error" : undefined}
            autocomplete="off"
            autocapitalize="off"
            spellcheck={false}
            onInput={(e) => {
              setName(e.currentTarget.value);
              setProblem(undefined);
            }}
          />
        </label>
        <Show when={problem()}>
          <p class="error" role="alert" id="rename-error">
            {problem()}
          </p>
        </Show>
        <div class="actions">
          <button type="button" onClick={props.onClose}>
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
