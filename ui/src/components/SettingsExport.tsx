// Eksport av grafikkvisningen som bilde, og av CAS-radene og objektene som tekstfiler.
import { createSignal, Show } from "solid-js";
import type { ViewId } from "../api";
import { copyImage, imageRequest, savePng } from "../exporting";
import { t } from "../i18n";
import { prefsApi } from "../prefsApi";
import Dialog from "./Dialog";
import { Check, Choice } from "./SettingsPreferences";

export default function SettingsExport(props: { onClose: () => void }) {
  const [view, setView] = createSignal<ViewId>("graphics");
  const [scale, setScale] = createSignal(2);
  const [transparent, setTransparent] = createSignal(false);
  const [status, setStatus] = createSignal<string>();
  const [problem, setProblem] = createSignal<string>();

  async function run(action: () => Promise<{ done: boolean } | void>, success: "saved" | "copied") {
    setStatus(undefined);
    setProblem(undefined);
    try {
      const result = await action();
      if (!result || result.done) setStatus(t(`export.${success}`));
    } catch (reason) {
      setProblem(t("export.failed", { reason: String(reason) }));
    }
  }

  const request = () => imageRequest(view(), scale(), transparent());

  return (
    <Dialog title={t("export.title")} onCancel={props.onClose}>
      <div class="wide-form">
        <fieldset class="export-group">
          <legend>{t("export.image")}</legend>
          <Choice<ViewId>
            label={t("prefs.view")}
            value={view()}
            options={[
              ["graphics", t("panel.graphics")],
              ["graphics2", t("panel.graphics2")],
            ]}
            onChange={setView}
          />
          <Choice
            label={t("export.scale")}
            value={scale()}
            options={[1, 2, 4].map((v) => [v, `${v}×`])}
            onChange={setScale}
          />
          <Check label={t("export.transparent")} checked={transparent()} onChange={setTransparent} />
          <div class="export-buttons">
            <button type="button" onClick={() => void run(() => savePng(request()), "saved")}>
              {t("export.png")}
            </button>
            <button type="button" onClick={() => void run(() => prefsApi.saveSvg(request()), "saved")}>
              {t("export.svg")}
            </button>
            <button type="button" onClick={() => void run(() => copyImage(request()), "copied")}>
              {t("export.copy")}
            </button>
          </div>
        </fieldset>
        <fieldset class="export-group">
          <legend>{t("export.data")}</legend>
          <div class="export-buttons">
            <button type="button" onClick={() => void run(prefsApi.saveMarkdown, "saved")}>
              {t("export.markdown")}
            </button>
            <button type="button" onClick={() => void run(prefsApi.saveCsv, "saved")}>
              {t("export.csv")}
            </button>
          </div>
        </fieldset>
        <Show when={status()}>
          <p class="hint" role="status">
            {status()}
          </p>
        </Show>
        <Show when={problem()}>
          <p class="error" role="alert">
            {problem()}
          </p>
        </Show>
        <div class="actions">
          <button type="button" class="primary" onClick={props.onClose}>
            {t("common.close")}
          </button>
        </div>
      </div>
    </Dialog>
  );
}
