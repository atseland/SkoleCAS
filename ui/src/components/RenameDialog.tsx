// Nytt navn på ett objekt, uten resten av egenskapene.
import { createSignal, Show } from "solid-js";
import { errorText, t } from "../i18n";
import { api } from "../api";
import { change, fail, objects } from "../state";
import Dialog from "./Dialog";
import Formula from "./Formula";
import { ariaBool } from "../aria";

export default function RenameDialog(props: { id: number; onClose: () => void }) {
  // oxlint-disable-next-line solid/reactivity -- navnet da dialogen åpnet (`Show keyed` gir ny dialog for et nytt objekt)
  const object = objects().find((o) => o.id === props.id);
  const before = object?.name ?? "";
  const [name, setName] = createSignal(before);
  const [problem, setProblem] = createSignal<string>();

  async function apply(event: SubmitEvent) {
    event.preventDefault();
    const next = name().trim();
    if (next === before) return props.onClose();
    const result = await change(api.updateObject(props.id, { name: next }));
    if (!result) return;
    if (result.status === "error") setProblem(errorText(result));
    else props.onClose();
  }

  return (
    <Dialog
      title={t("rename.title", { name: before })}
      subtitle={object && <Formula latex={object.latex} text={object.text} />}
      onCancel={props.onClose}
    >
      <form onSubmit={(event) => void apply(event).catch(fail)}>
        <label class="field-row">
          <span>{t("rename.label")}</span>
          <input
            ref={(input) => queueMicrotask(() => input.select())}
            type="text"
            class="field"
            required
            value={name()}
            aria-invalid={ariaBool(problem() !== undefined)}
            aria-describedby={problem() ? "rename-help rename-error" : "rename-help"}
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
            onInput={(e) => {
              setName(e.currentTarget.value);
              setProblem(undefined);
            }}
          />
        </label>
        <p class="hint" id="rename-help">
          {t("rename.help")}
        </p>
        <Show when={problem()}>
          <p class="error" role="alert" id="rename-error">
            {problem()}
          </p>
        </Show>
        <div class="actions">
          <button type="button" onClick={() => props.onClose()}>
            {t("common.cancel")}
          </button>
          <button type="submit" class="primary">
            {t("rename.submit")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
