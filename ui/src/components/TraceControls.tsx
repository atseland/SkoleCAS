// Knappene for sporene i grafikkfeltet: tøm, og velg om de skal lagres med dokumentet.
import { createResource, Show } from "solid-js";
import { announce } from "../a11y";
import { traceApi } from "../dynamicsApi";
import { t } from "../i18n";
import { calmRevision, change, fail } from "../state";

export default function TraceControls(props: { shown: boolean }) {
  const [info] = createResource(
    () => (props.shown ? calmRevision() + 1 : false),
    () => traceApi.info().catch((reason) => (fail(reason), undefined)),
  );

  async function clear() {
    if (await change(traceApi.clear())) announce(t("trace.cleared"));
  }

  return (
    <Show when={props.shown}>
      <div class="corner trace-corner" role="group" aria-label={t("trace.label")}>
        <button type="button" onClick={() => void clear()}>
          {t("trace.clear")}
        </button>
        <label>
          <input
            type="checkbox"
            checked={info.latest?.keep ?? false}
            onChange={(e) => void change(traceApi.keep(e.currentTarget.checked))}
          />
          {t("trace.keep")}
        </label>
      </div>
    </Show>
  );
}
