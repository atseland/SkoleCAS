// Knappene for sporene i grafikkfeltet: tøm, og velg om de skal lagres med dokumentet.
import { createDeferred, Show } from "solid-js";
import { announce } from "../a11y";
import { traceApi } from "../dynamicsApi";
import { t } from "../i18n";
import { calmRevision, change, fail } from "../state";

export default function TraceControls(props: { shown: boolean }) {
  // Skjult hentes ingenting, og forrige svar står (som `latest` i 1.x).
  const info = createDeferred(
    (previous?: Awaited<ReturnType<typeof traceApi.info>>) => {
      if (!props.shown) return previous;
      calmRevision();
      return traceApi.info().catch((reason) => (fail(reason), undefined));
    },
    { loadingValue: undefined },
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
            checked={info()?.keep ?? false}
            onChange={(e) => void change(traceApi.keep(e.currentTarget.checked))}
          />
          {t("trace.keep")}
        </label>
      </div>
    </Show>
  );
}
