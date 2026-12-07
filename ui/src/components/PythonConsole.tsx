// Resultatfeltet: utskrift, svar, plott, feil og sluttlinje som ett ark, med merker i margen.
// Feltet er en navngitt region som kan leses linje for linje, men ikke en live region; skjermleseren
// får utskriften gjennom announcer.ts.
import { createEffect, createSignal, For, Match, on, Show, Switch } from "solid-js";
import { language, t } from "../i18n";
import type { Chunk } from "../python/consoleModel";
import type { FigureData } from "../python/runner";
import { FigureActions, type ImageSource } from "./PythonFigureActions";
import PythonErrorCard from "./PythonErrorCard";
import PythonTurtle from "./PythonTurtle";

/** Sekunder med én desimal og riktig desimaltegn for språket. */
export const seconds = (s: number) =>
  new Intl.NumberFormat(language() === "en" ? "en-GB" : "nb-NO", { maximumFractionDigits: 1 }).format(s);

export default function PythonConsole(props: {
  chunks: Chunk[];
  /** Ledeteksten når programmet venter på input(), ellers null. */
  waitingFor: string | null;
  /** Koden er endret siden denne kjøringen. */
  stale: boolean;
  /** Ingenting er kjørt ennå. */
  empty: boolean;
  onAnswer: (line: string) => void;
  onGoTo: (line: number, file?: string) => void;
  /** Vis en fil programmet skrev, i editoren. */
  onOpenFile: (name: string) => void;
  onDownload: (name: string, bytes: Uint8Array) => void;
  /** Kopier figuren som bilde; gir false hvis utklippstavla ikke var tilgjengelig. */
  onCopyFigure: (n: number, png: ImageSource) => Promise<boolean>;
  onSaveFigure: (n: number, png: ImageSource) => void;
  /** Åpne «Send til grafikk» for en figur med data. */
  onSendFigure: (n: number, data: FigureData) => void;
  ref: (element: HTMLDivElement) => void;
}) {
  let box!: HTMLDivElement;
  let field: HTMLInputElement | undefined;
  const [following, setFollowing] = createSignal(true);
  const [missed, setMissed] = createSignal(false);

  const atBottom = () => box.scrollHeight - box.scrollTop - box.clientHeight < 24;
  const onScroll = () => {
    setFollowing(atBottom());
    if (atBottom()) setMissed(false);
  };
  const toEnd = () => {
    box.scrollTop = box.scrollHeight;
    setFollowing(true);
    setMissed(false);
    field?.focus();
  };

  // Følg med nederst så lenge eleven ikke har rullet opp for å lese.
  createEffect(
    on([() => props.chunks, () => props.waitingFor], () => {
      if (following()) queueMicrotask(() => (box.scrollTop = box.scrollHeight));
      else setMissed(true);
    }),
  );
  createEffect(() => {
    if (props.waitingFor !== null) queueMicrotask(() => field?.focus());
  });

  return (
    <div class="python-console-wrap">
      <div
        class="python-console"
        ref={(el) => {
          box = el;
          props.ref(el);
        }}
        onScroll={onScroll}
        role="region"
        aria-label={t("python.output")}
        tabindex="0"
      >
        <Show when={props.stale}>
          <p class="python-stale">{t("python.stale")}</p>
        </Show>
        <Show when={props.empty && props.chunks.length === 0 && props.waitingFor === null}>
          <p class="python-empty">{t("python.empty")}</p>
        </Show>
        <For each={props.chunks}>
          {(chunk) => (
            <Switch>
              <Match when={(chunk.kind === "stdout" || chunk.kind === "stderr") && chunk}>
                {(c) => <div class={`python-el python-${c().kind}`}>{c().text}</div>}
              </Match>
              <Match when={chunk.kind === "answer" && chunk}>
                {(c) => (
                  <div class="python-el python-answer" data-mark="▸">
                    {c().text}
                  </div>
                )}
              </Match>
              <Match when={chunk.kind === "figure" && chunk}>
                {(c) => (
                  <figure class="python-el python-figure" data-mark="▣">
                    <img src={c().url} width={c().width} height={c().height} alt={c().alt} />
                    <FigureActions
                      n={c().n}
                      png={() => c().png}
                      onCopy={props.onCopyFigure}
                      onSave={props.onSaveFigure}
                      onSend={c().data ? () => props.onSendFigure(c().n, c().data!) : undefined}
                    />
                  </figure>
                )}
              </Match>
              <Match when={chunk.kind === "turtle" && chunk}>
                {(c) => (
                  <PythonTurtle scene={c().scene} n={c().n} onCopy={props.onCopyFigure} onSave={props.onSaveFigure} />
                )}
              </Match>
              <Match when={chunk.kind === "file" && chunk}>
                {(c) => (
                  <p class="python-el python-file-el" data-mark="▤">
                    {c().changed ? t("python.files.changed", { name: c().name }) : t("python.files.created", { name: c().name })}{" "}
                    <Show
                      when={c().bytes}
                      fallback={
                        <button type="button" class="python-link" onClick={() => props.onOpenFile(c().name)}>
                          {t("python.files.show")}
                          <span class="visually-hidden"> {c().name}</span>
                        </button>
                      }
                    >
                      {(bytes) => (
                        <button type="button" class="python-link" onClick={() => props.onDownload(c().name, bytes())}>
                          {t("python.files.download")}
                          <span class="visually-hidden"> {c().name}</span>
                        </button>
                      )}
                    </Show>
                  </p>
                )}
              </Match>
              <Match when={chunk.kind === "error" && chunk}>
                {(c) => (
                  <div class="python-el python-error-el" data-mark="!">
                    <PythonErrorCard error={c().error} source={c().source} onGoTo={props.onGoTo} />
                  </div>
                )}
              </Match>
              <Match when={chunk.kind === "end" && chunk}>
                {(c) => (
                  <p class={`python-el python-end python-end-${c().status}`} data-mark={c().status === "done" ? "✓" : "■"}>
                    {c().status === "done"
                      ? t("python.end.done", { seconds: seconds(c().seconds) })
                      : c().line
                        ? t("python.end.stoppedAt", { line: c().line! })
                        : t("python.end.stopped")}
                  </p>
                )}
              </Match>
              <Match when={chunk.kind === "truncated"}>
                <p class="python-el python-truncated">{t("python.truncated")}</p>
              </Match>
            </Switch>
          )}
        </For>
        <Show when={props.waitingFor !== null}>
          <form
            class="python-el python-answer-form"
            data-mark="▸"
            onSubmit={(e) => {
              e.preventDefault();
              props.onAnswer(field!.value);
            }}
          >
            <input
              ref={field}
              aria-label={props.waitingFor || t("python.answerLabel")}
              aria-describedby="python-answer-help"
              autocomplete="off"
              spellcheck={false}
            />
            <button type="submit">{t("python.answerSend")}</button>
            <span id="python-answer-help" class="python-answer-help">
              {t("python.answerHelp")}
            </span>
          </form>
        </Show>
      </div>
      <Show when={!following() && (missed() || props.waitingFor !== null)}>
        <button
          type="button"
          class="python-to-end"
          classList={{ "python-to-answer": props.waitingFor !== null }}
          onClick={toEnd}
        >
          {props.waitingFor !== null ? t("python.toAnswer") : t("python.toEnd")}
          <span aria-hidden="true"> ↓</span>
        </button>
      </Show>
    </div>
  );
}
