// Feilkortet: hva som er galt, hvor, hva eleven kan prøve, og Pythons egen melding.
import { Show } from "solid-js";
import { t } from "../i18n";
import type { PyError } from "../python/runner";
import { explain } from "./pythonErrors";

export default function PythonErrorCard(props: {
  error: PyError;
  source: string | null;
  onGoTo: (line: number, file?: string) => void;
}) {
  const explanation = () => explain(props.error);
  const title = () => errorTitle(props.error);

  return (
    <section class="python-error" aria-label={title()}>
      <div class="python-error-head">
        <h3>{title()}</h3>
        <Show when={props.error.line}>
          {(line) => (
            <button type="button" onClick={() => props.onGoTo(line(), props.error.file ?? "")}>
              {props.error.file
                ? t("python.err.gotoIn", { line: line(), file: props.error.file })
                : t("python.err.goto", { line: line() })}
            </button>
          )}
        </Show>
      </div>
      <Show when={props.error.line && props.source !== null}>
        <p class="python-error-source">
          <span>
            {props.error.file
              ? t("python.err.lineIn", { line: props.error.line!, file: props.error.file })
              : t("python.err.line", { line: props.error.line! })}
          </span>{" "}
          <code>{props.source}</code>
        </p>
      </Show>
      <Show when={explanation()}>
        {(found) => (
          <p class="python-error-hint">
            <Show when={found().suggestion}>{(name) => <>{t("python.err.didYouMean", { name: name() })} </>}</Show>
            <Show when={found().hint}>{(hint) => t(hint())}</Show>
          </p>
        )}
      </Show>
      <p class="python-error-original">
        <span class="visually-hidden">{t("python.err.original")}: </span>
        <code>{props.error.message}</code>
      </p>
      <Show when={props.error.frames > 1}>
        <details>
          <summary>{t("python.err.path")}</summary>
          <pre>{props.error.traceback}</pre>
        </details>
      </Show>
    </section>
  );
}

/** Overskriften på kortet: norsk forklaring når vi kjenner feilen, ellers bare hvor den er. */
export function errorTitle(error: PyError) {
  const found = explain(error);
  if (found) return t(found.title, found.params);
  return error.line ? t("python.err.generic", { line: error.line }) : t("python.err.genericNoLine");
}

/** Kort tekst til skjermleseren: «Feil på linje 3. Python kjenner ikke navnet raduis». */
export function errorAnnouncement(error: PyError) {
  const found = explain(error);
  const title = found ? t(found.title, found.params) : error.message;
  if (error.line && error.file) return t("python.say.errorIn", { line: error.line, file: error.file, title });
  return error.line ? t("python.say.error", { line: error.line, title }) : t("python.say.errorNoLine", { title });
}
