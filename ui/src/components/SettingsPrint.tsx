// Utskriftsvisningen: grafikken som vektorbilde, objektene og CAS-radene, uten knapper og paneler.
import { createDeferred, For, Show, untrack } from "solid-js";
import type { ObjectDto, ResultLine } from "../api";
import { imageRequest } from "../exporting";
import { t } from "../i18n";
import { panels } from "../layout";
import { booleanValue, rowLines } from "../lists";
import { prefsApi } from "../prefsApi";
import { snapshot3d } from "../space/snapshot";
import { casRows, documentState, fail, objects } from "../state";
import { printPage } from "../transport";
import Formula from "./Formula";
import ResultLines from "./ResultLines";
import { useCover } from "../cover";
import { pngUrl, svgUrl } from "../canvas";
import Note from "./Note";

/** Linjene objektet står med på skjermen; ja/nei-svar skrives med ord. */
const printed = (o: ObjectDto): ResultLine[] => {
  const answer = booleanValue(o);
  return answer ? [{ sign: "equals", value: answer }] : o.result;
};

export default function SettingsPrint(props: { onClose: () => void }) {
  let view!: HTMLDivElement;
  // Uten 2D-grafikk på skjermen skrives bare 3D-visningen ut.
  const space = panels().includes("graphics3d");
  const flat = !space || panels().includes("graphics");
  // Bildene er øyeblikksbilder fra da visningen ble åpnet: `untrack`, så kameraet (for eksempel
  // automatisk rotering i 3D) og størrelsen ikke bestiller nye bilder.
  const picture = createDeferred(
    () =>
      untrack(() =>
        space
          ? snapshot3d(2, false)
              .then(pngUrl)
              .catch((reason) => (fail(reason), undefined))
          : undefined,
      ),
    { loadingValue: undefined },
  );
  const image = createDeferred(
    () =>
      untrack(() =>
        flat
          ? prefsApi
              .renderSvg(imageRequest("graphics", 1, false))
              .then(svgUrl)
              .catch((reason) => (fail(reason), undefined))
          : undefined,
      ),
    { loadingValue: undefined },
  );
  useCover(() => view);
  // Objekter en CAS-rad eier, står på raden sin; listen tar bare med resten.
  const listed = () => {
    const owned = new Set(casRows().flatMap((row) => row.owns ?? []));
    return objects().filter((o) => o.visible && !owned.has(o.id));
  };

  return (
    <div
      ref={view}
      class="print-view"
      role="dialog"
      aria-modal="true"
      aria-label={t("print.title")}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.preventDefault();
        props.onClose();
      }}
    >
      <div class="print-actions">
        <button
          type="button"
          class="primary"
          onClick={() => void printPage().catch(fail)}
        >
          {t("print.print")}
        </button>
        <button type="button" onClick={props.onClose}>
          {t("common.close")}
        </button>
      </div>
      <article>
        <h1>{documentState().name ?? t("document.untitled")}</h1>
        <Show when={image()}>
          {(src) => <img src={src()} alt={t("panel.graphics")} />}
        </Show>
        <Show when={picture()}>
          {(src) => <img src={src()} alt={t("panel.graphics3d")} />}
        </Show>
        <Show when={listed().length > 0}>
          <h2>{t("algebra.list")}</h2>
          <ul>
            <For each={listed()}>
              {(o) => (
                <li>
                  <Formula latex={o.latex} text={o.text} />
                  <ResultLines lines={printed(o)} space="\\quad " />
                  <Show when={o.note}>{(note) => <Note note={note()} />}</Show>
                </li>
              )}
            </For>
          </ul>
        </Show>
        <Show when={casRows().length > 0}>
          <h2>{t("panel.cas")}</h2>
          <ol>
            <For each={casRows()}>
              {(row) => (
                <Show
                  when={!row.subtask}
                  fallback={
                    /* Et deloppgavemerke er en overskrift, som i CAS-loggen; nummeret beholdes. */
                    <li class="print-subtask">
                      <h3>{row.subtask})</h3>
                      <Show when={row.note}>
                        {(note) => <Note note={note()} />}
                      </Show>
                    </li>
                  }
                >
                  <li>
                    <Show
                      when={row.inputLatex}
                      fallback={<code>{row.input}</code>}
                    >
                      <Formula latex={row.inputLatex} text={row.input} />
                    </Show>
                    <ResultLines lines={rowLines(row)} space="\\quad " />
                    <Show when={row.fromFigure}>
                      {(figure) => <Note class="cas-figure" note={figure()} />}
                    </Show>
                    {/* Punktene raden laget uten egen rad, som under raden på skjermen. */}
                    <Show when={row.newPoints}>
                      {(points) => (
                        <Note class="cas-new-points" note={points()} />
                      )}
                    </Show>
                    <Show when={row.note}>
                      {(note) => <Note note={note()} />}
                    </Show>
                  </li>
                </Show>
              )}
            </For>
          </ol>
        </Show>
      </article>
    </div>
  );
}
