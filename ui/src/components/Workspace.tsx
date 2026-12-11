// Kortene for det aktive arbeidsområdet: fast bredde for panelene, og grafikken tar resten.
import {
  createEffect,
  createSignal,
  For,
  lazy,
  Match,
  onSettled,
  Show,
  Loading,
  Switch,
} from "solid-js";
import { t } from "../i18n";
import { ANALYSIS_ICONS } from "../objectActions";
import { keyboardOpen } from "../keyboard";
import { setPropertiesFor } from "../selection";
import { closeRegression, openRegression } from "../regression";
import { documentState } from "../state";
import {
  app,
  drill,
  graphicsHideable,
  graphicsShown,
  defaultWidth,
  panels,
  setDrill,
  setPanelWidth,
  sizedPanel,
  toggleGraphics,
  widthOf,
  type PanelId,
} from "../layout";
import MathKeyboard from "./MathKeyboard";
import Panelhode from "./Panelhode";
import Splitter from "./Splitter";
import AngleBadge from "./AngleBadge";
import CalculatorPanel from "./CalculatorPanel";
import CasPanel from "./CasPanel";
import GraphicsView from "./GraphicsView";
import ProbabilityPanel from "./ProbabilityPanel";
import ProtocolPanel from "./ProtocolPanel";
import SheetPanel from "./SheetPanel";
import RegressionPanel from "./RegressionPanel";
import TablePanel from "./TablePanel";
import { ariaBool } from "../aria";

// three.js lastes først når 3D-panelet vises.
const SpaceView = lazy(() => import("./SpaceView"));
// CodeMirror og Ruff lastes først når Python-panelet vises, og Pyodide startes først da.
const PythonPanel = lazy(() => import("./PythonPanel"));

function Content(props: { panel: PanelId }) {
  return (
    <Switch fallback={<p class="hint">{t("panel.later")}</p>}>
      <Match when={props.panel === "probability"}>
        <ProbabilityPanel />
      </Match>
      <Match when={props.panel === "cas"}>
        {/* Loggen beholder teksten og valget mens Verditabell eller Steg for steg er åpen. */}
        <div class="panel-slot" hidden={drill() !== undefined}>
          <CasPanel />
        </div>
        <Show when={drill() === "table"}>
          <TablePanel />
        </Show>
        <Show when={drill() === "protocol"}>
          <ProtocolPanel />
        </Show>
        <Show when={drill() === "regression"}>
          <RegressionPanel />
        </Show>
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
      {/* Suspense bare rundt de lazy kortene: de vises når koden er lastet, uten noe imens. */}
      <Match when={props.panel === "python"}>
        <Loading>
          <PythonPanel />
        </Loading>
      </Match>
      <Match when={props.panel === "graphics3d"}>
        <Loading>
          <SpaceView />
        </Loading>
      </Match>
    </Switch>
  );
}

const ICON = {
  table: ANALYSIS_ICONS.table,
  protocol: "M10 6h10M10 12h10M10 18h10M4 5l1.5-1v4M4 12h2l-2 3h2",
  graphics: "M3 4h18v16H3zM6 16c3-8 5-8 6-4s3 4 6-4",
  regression: "M4 20 20 6M6 15h.01M9 14h.01M11 10h.01M15 10h.01M17 6h.01",
};
const Glyph = (props: { d: string }) => (
  <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
    <path d={props.d} />
  </svg>
);

/** Panelhodet for panelene som har ett; grafikken og Python har ingen (tittelen er bare for skjermlesere). */
function Header(props: { panel: PanelId }) {
  const cas = () => props.panel === "cas";
  // Verditabell og Steg for steg åpnes i stedet for CAS-loggen.
  const opened = () => (cas() ? drill() : undefined);
  const title = () => (opened() ? t(`panel.${opened()!}`) : t(`panel.${props.panel}`));
  return (
    <Panelhode
      title={title()}
      back={
        opened()
          ? {
              label: t("panel.cas"),
              // Regresjon lukkes først når tabellen er skrevet (`closeRegression`).
              onClick: () =>
                opened() === "regression" ? void closeRegression() : setDrill(undefined),
            }
          : undefined
      }
    >
      <Show when={["cas", "sheet"].includes(props.panel)}>
        <AngleBadge />
      </Show>
      {/* Hele verditabellen (flere funksjoner og Punkter) og Steg for steg vises i stedet for loggen. */}
      <Show when={!opened() && cas()}>
        {/* Verditabellen regnes ut i planet (`table_*`), så den hører til 2D. */}
        <Show when={documentState().surface === "plane"}>
          <button
            type="button"
            class="tekstknapp"
            aria-pressed="false"
            onClick={() => setDrill("table")}
          >
            <Glyph d={ICON.table} />
            {t("panel.table")}
          </button>
          {/* Regresjon tegner i grafikken i planet. */}
          <button
            type="button"
            class="tekstknapp"
            aria-pressed="false"
            onClick={() => openRegression()}
          >
            <Glyph d={ICON.regression} />
            {t("panel.regression")}
          </button>
        </Show>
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
      <Show when={graphicsHideable() && ["cas", "sheet"].includes(props.panel)}>
        <button
          type="button"
          class="ikonknapp"
          aria-pressed={ariaBool(graphicsShown())}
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

const HEADED: PanelId[] = ["cas", "sheet"];
/** 3D-kortet har sitt eget hode (tittel, «Se fra» og «Verktøy»), tegnet i SpaceView. */
const OWN_HEADER: PanelId[] = ["graphics3d"];

export default function Workspace() {
  // Egenskapsdialogen hører til delappen; en gammel forespørsel følger ikke med videre.
  createEffect(
    app,
    () => {
      setPropertiesFor(undefined);
    },
    { defer: true },
  );
  // Fast bredde bare når et annet panel deler plassen; ellers fyller panelet flaten.
  const fixed = (panel: PanelId) => (panels().length > 1 ? widthOf(panel) : undefined);
  const grid = (panel: PanelId) => panel === "graphics" || panel === "graphics3d";
  let main!: HTMLElement;
  const [room, setRoom] = createSignal(0);
  onSettled(() => {
    const watch = new ResizeObserver(() => setRoom(main.clientWidth - 24 - 12));
    watch.observe(main);
    return () => watch.disconnect();
  });
  return (
    <main class="workspace kropp" ref={main}>
      <For each={panels()}>
        {(panel) => (
          <section
            id={`panel-${panel}`}
            class={[`panel panel-${panel}`, { "panel-fast": fixed(panel) !== undefined }]}
            style={fixed(panel) ? { "--bredde": `${fixed(panel)}px` } : undefined}
            aria-label={t(`panel.${panel}`)}
          >
            <Show
              when={HEADED.includes(panel)}
              fallback={
                <Show when={!OWN_HEADER.includes(panel)}>
                  <h2 class="visually-hidden">{t(`panel.${panel}`)}</h2>
                </Show>
              }
            >
              <Header panel={panel} />
            </Show>
            <Content panel={panel} />
            {/* Over grafikken, aldri over panelet. */}
            <Show when={grid(panel) && keyboardOpen()}>
              <MathKeyboard />
            </Show>
            {/* Uten grafikk (Kalkulator, skjult grafikk) er tastaturet dokket nederst i det siste panelet,
                så feltet og tastene over det rykker opp i stedet for å bli dekket. */}
            <Show
              when={keyboardOpen() && !graphicsShown() && panel === panels()[panels().length - 1]}
            >
              <MathKeyboard docked />
            </Show>
          </section>
        )}
      </For>
      <Show when={sizedPanel()}>
        {(panel) => (
          <Splitter
            value={widthOf(panel())!}
            default={defaultWidth()!}
            room={room}
            controls={`panel-${panel()}`}
            onChange={setPanelWidth}
          />
        )}
      </Show>
    </main>
  );
}
