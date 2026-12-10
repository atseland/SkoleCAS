// Måledata kopiert til grafikken: utsnittet legges rundt punktene, og kopien kvitteres med «Angre».
import { flowApi } from "./flow";
import { t } from "./i18n";
import { showPanel } from "./layout";
import { applySettings, docSettings, ratioOf } from "./prefs";
import type { Camera, Size } from "./render";
import { change, documentState, fail, objects, pauseAll } from "./state";
import { inform } from "./toast";
import { cameras, requestFit } from "./viewstate";

/** Luft rundt punktene, som andel av utstrekningen på hver side. */
const MARGIN = 0.15;
/** Så mye kan den ene aksen bli skviset før aksene får ulik målestokk. */
const SQUEEZE = 4;

/** Midten og utstrekningen med luft; like verdier får en utstrekning å vises i. */
function range(values: number[]): [middle: number, span: number] {
  const low = Math.min(...values);
  const high = Math.max(...values);
  const span = high - low || Math.abs(high) || 1;
  return [(low + high) / 2, span * (1 + 2 * MARGIN)];
}

/**
 * Kameraet som viser alle punktene i en visning med størrelsen `size`. Forholdet mellom aksene,
 * `ratio`, beholdes så lenge begge får brukbar plass; ellers likt, og ellers det punktene krever.
 */
function around(points: [number, number][], size: Size, ratio: number) {
  const [cx, width] = range(points.map((p) => p[0]));
  const [cy, height] = range(points.map((p) => p[1]));
  const filling = size.height / height / (size.width / width);
  const usable = (r: number) => r / filling <= SQUEEZE && filling / r <= SQUEEZE;
  const chosen = [ratio, 1].find(usable) ?? filling;
  const scale = Math.min(size.width / width, size.height / (height * chosen));
  return { camera: { cx, cy, scale } satisfies Camera, ratio: chosen };
}

/**
 * Legg utsnittet i `view` rundt punktene. Gir `true` når aksene måtte få ny målestokk. Gjelder ikke
 * `valid` lenger når grafikken har en størrelse, endres ingenting.
 */
export async function fitPoints(points: [number, number][], valid: () => boolean = () => true) {
  const size = await requestFit("graphics");
  // Grafikken kan ha blitt tegnet først i en annen oppgave eller et annet dokument.
  if (!valid()) return false;
  const before = ratioOf("graphics");
  const found = around(points, size, before);
  cameras.graphics[1](found.camera);
  if (found.ratio === before) return false;
  const settings = docSettings();
  const graphics = { ...settings.graphics, lockRatio: found.ratio === 1, ratio: found.ratio };
  await applySettings({ ...settings, graphics });
  return found.ratio !== 1;
}

/** Vis punktene og modellen (objektene `ids`) som nettopp er kopiert, og kvitter for det. */
export async function showCopied(ids: number[], points: [number, number][]) {
  const camera = cameras.graphics[0]();
  const settings = docSettings();
  const [data, model] = ids.map((id) => objects().find((o) => o.id === id)?.name ?? "");
  showPanel("graphics");
  try {
    const unequal = await fitPoints(points);
    const revision = documentState().revision;
    const copied = () => t("dataview.copied", { data, model });
    inform(unequal ? () => `${copied()} ${t("dataview.unequal")}` : copied, "info", {
      action: {
        label: () => t("flow.undo"),
        run: () => {
          pauseAll();
          void change(flowApi.undoAt(revision)).then(async (undone) => {
            if (!undone) return;
            cameras.graphics[1](camera);
            await applySettings({ ...docSettings(), graphics: settings.graphics }).catch(fail);
          });
        },
      },
      valid: () => documentState().revision === revision,
    });
  } catch (reason) {
    fail(reason);
  }
}
