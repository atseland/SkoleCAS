// Kortene for det aktive arbeidsområdet: fast bredde for panelene, og grafikken tar resten.
import { For, lazy, Match, Show, Switch } from "solid-js";
import { t } from "../i18n";
import { keyboardOpen } from "../keyboard";
import {
  app,
  drill,
  graphicsHideable,
  graphicsShown,
  panels,
  setDrill,
  toggleGraphics,
  widthOf,
  type PanelId,
} from "../layout";
import MathKeyboard from "./MathKeyboard";
import Panelhode from "./Panelhode";
import AlgebraPanel from "./AlgebraPanel";
import AngleBadge from "./AngleBadge";
import CalculatorPanel from "./CalculatorPanel";
import CasPanel from "./CasPanel";
import GraphicsView from "./GraphicsView";
import ProbabilityPanel from "./ProbabilityPanel";
import ProtocolPanel from "./ProtocolPanel";
import SheetPanel from "./SheetPanel";
import TablePanel from "./TablePanel";
import ToolsPanel from "./ToolsPanel";

// three.js lastes først når 3D-panelet vises.
const SpaceView = lazy(() => import("./SpaceView"));
// CodeMirror og Ruff lastes først når Python-panelet vises, og Pyodide startes først da.
const PythonPanel = lazy(() => import("./PythonPanel"));

function Content(props: { panel: PanelId }) {
  return (
    <Switch fallback={<p class="hint">{t("panel.later")}</p>}>
      <Match when={props.panel === "algebra"}>
        {/* Utforsk beholder teksten og valget mens Verditabell eller Steg for steg er åpen. */}
        <div class="panel-slot" hidden={drill() !== undefined}>
          <AlgebraPanel />
        </div>
        <Show when={drill() === "table"}>
          <TablePanel />
        </Show>
        <Show when={drill() === "protocol"}>
          <ProtocolPanel />
        </Show>
      </Match>
      <Match when={props.panel === "tools"}>
        <ToolsPanel />
      </Match>
      <Match when={props.panel === "probability"}>
        <ProbabilityPanel />
      </Match>
      <Match when={props.panel === "cas"}>
        <CasPanel />
      </Match>
      <Match when={props.panel === "calculator"}>
        <CalculatorPanel />
      </Match>
      <Match when={props.panel === "graphics"}>
        <GraphicsView view="graphics" />
      </Match>
      <Match when={props.panel === "graphics2"}>
        <GraphicsView view="graphics2" />
      </Match>
      <Match when={props.panel === "sheet"}>
        <SheetPanel />
      </Match>
      <Match when={props.panel === "python"}>
        <PythonPanel />
      </Match>
      <Match when={props.panel === "graphics3d"}>
        <SpaceView />
      </Match>
    </Switch>
  );
}

const ICON = {
  table: "M3 5h18v14H3zM3 10h18M11 5v14",
  protocol: "M10 6h10M10 12h10M10 18h10M4 5l1.5-1v4M4 12h2l-2 3h2",
  graphics: "M3 4h18v16H3zM6 16c3-8 5-8 6-4s3 4 6-4",
};
const Glyph = (props: { d: string }) => (
  <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
    <path d={props.d} />
  </svg>
);

/** Panelhodet for panelene som har ett; grafikken og Python har ingen (tittelen er bare for skjermlesere). */
function Header(props: { panel: PanelId }) {
  const algebra = () => props.panel === "algebra";
  const title = () => (algebra() && drill() ? t(`panel.${drill()!}`) : t(`panel.${props.panel}`));
  return (
    <Panelhode
      title={title()}
      back={
        algebra() && drill()
          ? { label: t("panel.algebra"), onClick: () => setDrill(undefined) }
          : undefined
      }
    >
      <Show when={["algebra", "cas", "sheet"].includes(props.panel)}>
        <AngleBadge />
      </Show>
      <Show when={algebra() && !drill()}>
        <Show when={app() === "geometry"}>
          <button
            type="button"
            class="tekstknapp"
            aria-pressed="false"
            onClick={() => setDrill("protocol")}
          >
            <Glyph d={ICON.protocol} />
            {t("panel.protocol")}
          </button>
        </Show>
        <button
          type="button"
          class="ikonknapp"
          aria-label={t("panel.table")}
          title={t("panel.table")}
          onClick={() => setDrill("table")}
        >
          <Glyph d={ICON.table} />
        </button>
      </Show>
      <Show when={graphicsHideable() && ["cas", "sheet"].includes(props.panel)}>
        <button
          type="button"
          class="ikonknapp"
          aria-pressed={graphicsShown()}
          aria-label={t("panel.showGraphics")}
          title={graphicsShown() ? t("panel.hideGraphics") : t("panel.showGraphics")}
          onClick={toggleGraphics}
        >
          <Glyph d={ICON.graphics} />
        </button>
      </Show>
    </Panelhode>
  );
}

const HEADED: PanelId[] = ["algebra", "cas", "sheet", "tools"];

export default function Workspace() {
  const grid = (panel: PanelId) => panel === "graphics" || panel === "graphics3d";
  return (
    <main class="workspace kropp">
      <For each={panels()}>
        {(panel) => (
          <section
            class={`panel panel-${panel}`}
            classList={{ "panel-fast": widthOf(panel) !== undefined }}
            style={widthOf(panel) ? { "--bredde": `${widthOf(panel)}px` } : undefined}
            aria-label={t(`panel.${panel}`)}
          >
            <Show when={HEADED.includes(panel)} fallback={<h2 class="visually-hidden">{t(`panel.${panel}`)}</h2>}>
              <Header panel={panel} />
            </Show>
            <Content panel={panel} />
            {/* Over grafikken, aldri over panelet. */}
            <Show when={grid(panel) && keyboardOpen()}>
              <MathKeyboard />
            </Show>
            {/* Uten grafikk (Kalkulator, skjult grafikk) er tastaturet dokket nederst i det siste panelet,
                så feltet og tastene over det rykker opp i stedet for å bli dekket. */}
            <Show when={keyboardOpen() && !graphicsShown() && panel === panels()[panels().length - 1]}>
              <MathKeyboard docked />
            </Show>
          </section>
        )}
      </For>
    </main>
  );
}
