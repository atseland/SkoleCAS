// Utskriftsvisningen: grafikken som vektorbilde, objektene og CAS-radene, uten knapper og paneler.
import { createResource, For, onCleanup, onMount, Show } from "solid-js";
import { imageRequest } from "../exporting";
import { t } from "../i18n";
import { panels } from "../layout";
// --- lists ---
import { booleanValue } from "../lists";
import { prefsApi } from "../prefsApi";
import { snapshot3d } from "../space/snapshot";
import { casRows, documentState, fail, objects } from "../state";
import { printPage } from "../transport";
import Formula from "./Formula";

export default function SettingsPrint(props: { onClose: () => void }) {
  let view!: HTMLDivElement;
  const before = document.activeElement;
  // --- 3d export --- uten 2D-grafikk på skjermen skrives bare 3D-visningen ut.
  const space = panels().includes("graphics3d");
  const flat = !space || panels().includes("graphics");
  const [picture] = createResource(
    () => space,
    () =>
      snapshot3d(2, false)
        .then((canvas) => canvas.toDataURL("image/png"))
        .catch((reason) => (fail(reason), undefined)),
  );
  const [image] = createResource(
    () => flat,
    () =>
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
        <Show when={picture()}>{(src) => <img src={src()} alt={t("panel.graphics3d")} />}</Show>
        <Show when={objects().length > 0}>
          <h2>{t("panel.algebra")}</h2>
          <ul>
            <For each={objects().filter((o) => o.visible)}>
              {(o) => (
                <li>
                  <Formula latex={o.latex} text={o.text} />
                  {/* --- lists --- ja/nei-svar skrives med ord. */}
                  <Show when={booleanValue(o) ?? o.decimalValue}>
                    {(v) => (
                      // --- conic --- en likning står etter en pil.
                      <Formula
                        latex={`\\quad ${o.conic ? "\\rightarrow" : o.boolean === undefined ? "\\approx" : "="} ${v().latex}`}
                        text={v().text}
                        lead={o.conic ? "a11y.gives" : o.boolean === undefined ? "a11y.approx" : "a11y.equals"}
                      />
                    )}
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
