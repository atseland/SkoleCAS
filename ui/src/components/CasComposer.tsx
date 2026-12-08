// Inntastingen nederst i CAS-flaten: den neste raden, som ennå ikke er lagret, med «Neste steg» og
// feilen for det som er skrevet.
import { Show } from "solid-js";
import { t } from "../i18n";
import Komponist from "./Komponist";
import InputError from "./InputError";
import NextSteps from "./CasNextSteps";
import { type CasCtx } from "./CasController";

export default function CasComposer(props: { ctx: CasCtx }) {
  const { composer, composerFailure, text, setDraft, run, enterMode, keys, setActive, current, show } = props.ctx;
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
