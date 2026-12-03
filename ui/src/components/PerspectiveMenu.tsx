// Navngitte perspektiver i «Perspektiver»-menyen: bytt, lagre oppsettet som vises, og slett.
import { createResource, createSignal, For, Show } from "solid-js";
import { announce } from "../a11y";
import { perspectiveApi, type Perspective, type PerspectiveScope, type Perspectives } from "../dynamicsApi";
import { examActive } from "../exam";
import { t } from "../i18n";
import { layoutState, restoreLayout, setPerspective } from "../layout";
import { change, documentState, fail } from "../state";
import Icon from "./Icon";

export default function PerspectiveMenu() {
  // Dokumentets navn skifter når et annet dokument åpnes; da hentes listen på nytt.
  const [found, { mutate }] = createResource(
    () => [documentState().name ?? "", documentState().canUndo] as const,
    () => perspectiveApi.list().catch((reason) => (fail(reason), undefined)),
  );
  const [name, setName] = createSignal("");
  const [everywhere, setEverywhere] = createSignal(false);
  const entries = (): [PerspectiveScope, Perspective][] => {
    const all: Perspectives = found.latest ?? { document: [], app: [] };
    return [
      ...all.document.map((p) => ["document", p] as [PerspectiveScope, Perspective]),
      ...all.app.map((p) => ["app", p] as [PerspectiveScope, Perspective]),
    ];
  };

  /** `change` melder fra selv når motoren avviser. */
  async function update(action: Promise<Perspectives>) {
    const next = await change(action);
    if (next) mutate(next);
    return next !== undefined;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    const wanted = name().trim();
    if (!wanted) return;
    if (await update(perspectiveApi.save(wanted, everywhere() ? "app" : "document", layoutState()))) {
      setName("");
      announce(t("perspective.saved", { name: wanted }));
    }
  }

  function apply(perspective: Perspective) {
    restoreLayout(perspective.layout);
    // Menyen blir stående, så man kan bytte tilbake.
    setPerspective(true);
    announce(t("perspective.applied", { name: perspective.name }));
  }

  return (
    <div class="named-perspectives" role="group" aria-label={t("perspective.named")}>
      <Show when={entries().length > 0}>
        <ul>
          <For each={entries()}>
            {([scope, perspective]) => (
              <li data-scope={scope}>
                <button type="button" class="apply" onClick={() => apply(perspective)}>
                  {perspective.name}
                  <Show when={scope === "app"}>
                    <span class="scope"> ({t("perspective.everywhere")})</span>
                  </Show>
                </button>
                <button
                  type="button"
                  class="icon-button"
                  aria-label={t("perspective.delete", { name: perspective.name })}
                  title={t("perspective.delete", { name: perspective.name })}
                  onClick={() => void update(perspectiveApi.delete(perspective.name, scope))}
                >
                  <Icon name="close" />
                </button>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <form onSubmit={save}>
        <input
          type="text"
          class="field"
          aria-label={t("perspective.name")}
          placeholder={t("perspective.name")}
          maxlength="60"
          value={name()}
          onInput={(e) => setName(e.currentTarget.value)}
        />
        <label>
          <input
            type="checkbox"
            checked={everywhere()}
            // --- skall --- appens perspektiver er skjult under eksamen.
            disabled={examActive()}
            onChange={(e) => setEverywhere(e.currentTarget.checked)}
          />
          {t("perspective.forAll")}
        </label>
        <button type="submit" disabled={!name().trim()}>
          {t("perspective.save")}
        </button>
      </form>
    </div>
  );
}
