// Feilkortet: hva som gikk galt med elevens ord, hva eleven kan prøve, og en vei videre. Pythons egen
// melding ligger sammenfoldet nederst. Kortet er aldri rødt (`penn` på `fysikk-flate`), og koden gjentas
// ikke: editoren markerer allerede linjen.
import { Show } from "solid-js";
import { t } from "../i18n";
import type { PyError } from "../python/runner";
import { explain } from "./pythonErrors";

export default function PythonErrorCard(props: {
  error: PyError;
  onGoTo: (line: number, file?: string) => void;
  /** Bytt det feilstavede navnet med forslaget fra Python på feillinjen. */
  onFix: (line: number, wrong: string, right: string, file?: string) => void;
}) {
  const explanation = () => explain(props.error);
  const title = () => errorTitle(props.error);
  /** «Mente du <radius>?»: teksten før og etter navnet, så navnet kan settes i fet. */
  const mean = () => t("python.err.didYouMean", { name: "\u0001" }).split("\u0001");
  const fix = () => {
    const found = explanation();
    const { line, name } = props.error;
    return found?.suggestion && name && line
      ? { line, wrong: name, right: found.suggestion }
      : null;
  };

  return (
    <section class="feilkort python-error" aria-label={title()}>
      <div class="python-error-head">
        <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
          <circle cx="12" cy="12" r="9" />
          <path d="M12 7.5v5.5M12 16.5h.01" />
        </svg>
        <h3>{title()}</h3>
      </div>
      <Show when={explanation()}>
        {(found) => (
          <p class="python-error-hint">
            <Show when={found().suggestion}>
              {(name) => (
                <>
                  {mean()[0]}
                  <b>{name()}</b>
                  {mean()[1]}{" "}
                </>
              )}
            </Show>
            <Show when={found().hint}>{(hint) => t(hint())}</Show>
          </p>
        )}
      </Show>
      <Show when={fix() || props.error.line}>
        <div class="knapperad python-error-actions">
          <Show when={fix()}>
            {(f) => (
              <button
                type="button"
                class="tekstknapp kant"
                onClick={() => props.onFix(f().line, f().wrong, f().right, props.error.file ?? "")}
              >
                {t("python.err.switchTo")} <span class="mono">{f().right}</span>
              </button>
            )}
          </Show>
          <Show when={props.error.line}>
            {(line) => (
              <button
                type="button"
                class="tekstknapp kant"
                onClick={() => props.onGoTo(line(), props.error.file ?? "")}
              >
                {props.error.file
                  ? t("python.err.gotoIn", { line: line(), file: props.error.file })
                  : t("python.err.goto", { line: line() })}
              </button>
            )}
          </Show>
        </div>
      </Show>
      <details class="sammenlegg python-error-original">
        <summary>
          <svg class="ik ik-s" viewBox="0 0 24 24" aria-hidden="true">
            <path d="m6 9 6 6 6-6" />
          </svg>
          {t("python.err.showOriginal")}
        </summary>
        <pre class="mono">
          {props.error.frames > 1 ? props.error.traceback : props.error.message}
        </pre>
      </details>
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
  if (error.line && error.file)
    return t("python.say.errorIn", { line: error.line, file: error.file, title });
  return error.line
    ? t("python.say.error", { line: error.line, title })
    : t("python.say.errorNoLine", { title });
}
