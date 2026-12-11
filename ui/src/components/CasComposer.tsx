// Inntastingen nederst i CAS-flaten: den neste raden, som ennå ikke er lagret, med «Neste steg»,
// feilen for det som er skrevet og knappen «Ny deloppgave d)» (Alt+D, U5).
import { Show } from "solid-js";
import { t } from "../i18n";
import { subtasks } from "../state";
import Komponist from "./Komponist";
import InputError from "./InputError";
import NextSteps from "./CasNextSteps";
import { NEW_SUBTASK_SHORTCUT, type CasCtx } from "./CasController";

export default function CasComposer(props: { ctx: CasCtx }) {
  // oxlint-disable-next-line solid/reactivity -- `ctx` er samme objekt så lenge CAS-panelet lever
  const ctx = props.ctx;
  const {
    composer,
    composerFailure,
    text,
    setDraft,
    run,
    enterMode,
    keys,
    setActive,
    current,
    show,
  } = ctx;
  return (
    <Komponist
      label={t("cas.label", { row: composer() })}
      id="cas-ny"
      complete="cas"
      name={t("cas.input", { row: composer() })}
      placeholder={t("cas.placeholder")}
      value={text(composer())}
      onInput={(value) => setDraft(composer(), value)}
      onSubmit={() => run(composer(), enterMode(composer()), true)}
      send={t("cas.send")}
      onKeyDown={(event) => keys(event, composer())}
      onFocus={() => setActive(composer())}
      invalid={composerFailure() !== undefined}
      describedBy={composerFailure() ? `cas-error-${composer()}` : "cas-keys"}
      rowNumber={composer()}
      aside={
        <Show when={subtasks().next}>
          {(letter) => (
            <button
              type="button"
              class="tekstknapp kant chip cas-new-subtask"
              aria-keyshortcuts={NEW_SUBTASK_SHORTCUT}
              title={t("cas.newSubtaskKey")}
              onPointerDown={(e) => e.preventDefault()}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => props.ctx.newSubtask()}
            >
              {t("cas.newSubtask", { letter: letter() })}{" "}
              <kbd aria-hidden="true">{NEW_SUBTASK_SHORTCUT}</kbd>
            </button>
          )}
        </Show>
      }
    >
      <Show when={current() === composer() && text(composer()).trim() !== ""}>
        <NextSteps ctx={props.ctx} row={composer()} saved={false} />
      </Show>
      <Show when={composerFailure()}>
        {(e) => (
          <InputError
            error={e()}
            id={`cas-error-${composer()}`}
            onCreateSliders={() => void show(composer(), true, true)}
          />
        )}
      </Show>
    </Komponist>
  );
}
