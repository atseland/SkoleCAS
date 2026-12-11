// Regresjonsvisningen i CAS-panelet (docs/regresjon.md): kommandoene i
// crates/skolecas-api/src/regression.rs og det visningen deler med grafikken (modellen som vises
// stiplet og punktet som er valgt i tabellen). Dataene og modellene er vanlige CAS-rader; her lagres
// ingenting av dem.
import { createEffect, createRoot, createSignal, runWithOwner } from "solid-js";
import { onNewDocument, onSurfaceChange } from "./documentScope";
import type { CasResult, DrawList, ViewId } from "./api";
import type {
  ManualTable,
  ModelFit,
  RegressionDataReply,
  RegressionModel,
  RegressionModelsReply,
  RegressionOptions,
} from "./generated/dto";
import { drill, setDrill, showPanel } from "./layout";
import type { Camera, Size } from "./render";
import { coalescing } from "./queue";
import { calmRevision, fail, revision } from "./state";
import { EngineFailure, call } from "./transport";
import { viewportOf } from "./viewstate";
export { REGRESSION_MODELS } from "./generated/dto";
export type { ModelFit, RegressionModel, RegressionOptions };

export type Point = [string, string];

export const regressionApi = {
  datasets: () => call<ManualTable[]>("regression_datasets"),
  setData: (id: number | null, rows: Point[]) =>
    call<RegressionDataReply>("regression_data_set", { id, rows }),
  models: (id: number, options: RegressionOptions) =>
    call<RegressionModelsReply>("regression_models", { id, options }),
  overlay: (
    id: number,
    model: RegressionModel | null,
    options: RegressionOptions,
    selected: number | null,
    viewport: ReturnType<typeof viewportOf>,
  ) => call<DrawList>("regression_overlay", { id, model, options, selected, viewport }),
  apply: (id: number, model: RegressionModel, options: RegressionOptions) =>
    call<CasResult>("regression_apply", { id, model, options }),
};

/** Datasettet visningen viser; `null` er en tom tabell som ennå ikke er en rad. */
export const [dataset, setDataset] = createSignal<number | null>(null);
/** Modellen som tegnes stiplet: den eleven peker på, ellers den som er valgt.
 * `ownedWrite` her og på `selectedPoint`: visningen nullstiller dem i sin egen opprydding. */
export const [shownModel, setShownModel] = createSignal<RegressionModel | undefined>(undefined, {
  ownedWrite: true,
});
export const [modelOptions, setModelOptions] = createSignal<RegressionOptions>({
  degree: 2,
  natural: false,
  custom: "",
});
/** Raden i tabellen som er valgt, fra 0; punktet ringes inn i grafikken. */
export const [selectedPoint, setSelectedPoint] = createSignal<number | undefined>(undefined, {
  ownedWrite: true,
});

/** Åpne visningen, med datasettet `id` (inngang B) eller en tom tabell (inngang A). */
export function openRegression(id: number | null = null) {
  setDataset(id);
  setShownModel(undefined);
  setSelectedPoint(undefined);
  setDrill("regression");
  // Punktene og modellene vises i grafikken, så den hentes fram om eleven har skjult den.
  showPanel("graphics");
}

/** Det visningen må gjøre før den lukkes; feiler når motoren avviser det som står i tabellen. */
let beforeClose: (() => Promise<unknown>) | undefined;
/** Panelet melder hva som skal sendes før lukking. Returverdien melder det av. */
export function onRegressionClose(settle: () => Promise<unknown>) {
  beforeClose = settle;
  return () => {
    if (beforeClose === settle) beforeClose = undefined;
  };
}

/**
 * Tilbakepilen: lukk visningen når det som står i tabellen, er skrevet. Avviser motoren det, blir
 * visningen stående med feilen og utkastet.
 */
export async function closeRegression() {
  try {
    await beforeClose?.();
  } catch (reason) {
    if (!(reason instanceof EngineFailure)) fail(reason);
    return;
  }
  setDrill(undefined);
}

/** Datasettene i dokumentet, for «Regresjon …» under en listerad. */
const [datasets, setDatasets] = createSignal<ReadonlySet<number>>(new Set<number>());
let watching = false;
/** Er objektet `id` et datasett (en liste med punkter skrevet rett ut)? */
export function isDataset(id: number | undefined) {
  if (!watching) {
    watching = true;
    // Uten eier: i Solid 2 hører en indre `createRoot` ellers til komponenten som spør først, og
    // forsvinner med den. Effekten skal leve hele økten, som i 1.9.
    runWithOwner(null, () =>
      createRoot(() =>
        createEffect(
          // Står stille mens noe dras, så drabevegelsen ikke henter datasettene for hvert steg.
          calmRevision,
          () => {
            regressionApi
              .datasets()
              .then((found) => setDatasets(new Set(found.map((d) => d.id))))
              .catch(fail);
          },
        ),
      ),
    );
  }
  return id !== undefined && datasets().has(id);
}

function clear() {
  setDataset(null);
  setShownModel(undefined);
  setSelectedPoint(undefined);
  setModelOptions({ degree: 2, natural: false, custom: "" });
}
// Valgene viser til objekter i dokumentet og på flaten.
onNewDocument(clear);
onSurfaceChange(clear);

const NOTHING: DrawList = { items: [] };

/** Det visningen tegner over grafikken `view`: modellen stiplet og det valgte punktet. */
export function regressionOverlay(view: ViewId, camera: () => Camera, size: () => Size) {
  const [overlay, setOverlay] = createSignal<DrawList>(NOTHING);
  // Bare det nyeste spørsmålet sendes, og et svar som er foreldet, vises ikke.
  const ask = coalescing((job: () => Promise<void>) => job().catch(fail));
  let asked = 0;
  /** Datasettet og modellen den viste kurven gjelder. */
  let drawn = "";
  createEffect(
    () => {
      revision();
      return {
        id: dataset(),
        open: drill() === "regression" && view === "graphics",
        s: size(),
        cam: camera(),
        model: shownModel() ?? null,
        options: modelOptions(),
        selected: selectedPoint() ?? null,
      };
    },
    ({ id, open, s, cam, model, options, selected }) => {
      const mine = ++asked;
      // Byttes datasett eller modell, fjernes den gamle kurven med en gang, ikke først når den nye
      // er regnet ut. Når bare utsnittet endres, står den til den nye kommer.
      const showing = JSON.stringify([id, model, options]);
      if (showing !== drawn) {
        drawn = showing;
        setOverlay(NOTHING);
      }
      if (
        !open ||
        id === null ||
        s.width < 1 ||
        s.height < 1 ||
        (model === null && selected === null)
      ) {
        ask.drop();
        setOverlay(NOTHING);
        return;
      }
      const vp = viewportOf(cam, s);
      void ask(async () => {
        const list = await regressionApi.overlay(id, model, options, selected, vp);
        if (mine === asked) setOverlay(list);
      });
    },
  );
  return overlay;
}
