// Utskriftsvisningen: grafikken som vektorbilde, objektene og CAS-radene, uten knapper og paneler.
import { createResource, For, onCleanup, onMount, Show } from "solid-js";
import { imageRequest } from "../exporting";
import { t } from "../i18n";
import { prefsApi } from "../prefsApi";
import { casRows, documentState, fail, objects } from "../state";
import { printPage } from "../transport";
import Formula from "./Formula";

export default function SettingsPrint(props: { onClose: () => void }) {
  let view!: HTMLDivElement;
  const before = document.activeElement;
  const [image] = createResource(() =>
    prefsApi
      .renderSvg(imageRequest("graphics", 1, false))
      .then((svg) => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`)
      .catch((reason) => (fail(reason), undefined)),
  );
  onMount(() => view.querySelector("button")?.focus());
  onCleanup(() => before instanceof HTMLElement && before.isConnected && before.focus());
  // --- a11y --- Utskriftsvisningen dekker appen, så resten tas ut av tastaturrekkefølgen.
  onMount(() => {
    const others = [...(view.parentElement?.children ?? [])].filter(
      (e): e is HTMLElement => e instanceof HTMLElement && e !== view && !e.inert,
    );
    others.forEach((e) => (e.inert = true));
    onCleanup(() => others.forEach((e) => (e.inert = false)));
  });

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
        <button type="button" class="primary" onClick={() => void printPage().catch(fail)}>
          {t("print.print")}
        </button>
        <button type="button" onClick={props.onClose}>
          {t("common.close")}
        </button>
      </div>
      <article>
        <h1>{documentState().name ?? t("document.untitled")}</h1>
        <Show when={image()}>{(src) => <img src={src()} alt={t("panel.graphics")} />}</Show>
        <Show when={objects().length > 0}>
          <h2>{t("panel.algebra")}</h2>
          <ul>
            <For each={objects().filter((o) => o.visible)}>
              {(o) => (
                <li>
                  <Formula latex={o.latex} text={o.text} />
                  <Show when={o.decimalValue}>
                    {(v) => <Formula latex={`\\quad \\approx ${v().latex}`} text={v().text} lead="a11y.approx" />}
                  </Show>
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
                <li>
                  <Show when={row.inputLatex} fallback={<code>{row.input}</code>}>
                    <Formula latex={row.inputLatex} text={row.input} />
                  </Show>
                  <Show when={row.output}>
                    {(o) => <Formula latex={`\\quad \\rightarrow ${o().latex}`} text={o().text} lead="a11y.gives" />}
                  </Show>
                </li>
              )}
            </For>
          </ol>
        </Show>
      </article>
    </div>
  );
}
