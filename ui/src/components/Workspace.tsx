// Panelene side om side, med skillelinjer som kan dras.
import { For, lazy, Match, Show, Switch } from "solid-js";
import { t } from "../i18n";
import { panels, setWeights, weight, type PanelId } from "../layout";
import AlgebraPanel from "./AlgebraPanel";
// --- vinkler ---
import AngleBadge from "./AngleBadge";
// --- /vinkler ---
import CalculatorPanel from "./CalculatorPanel";
import CasPanel from "./CasPanel";
import GraphicsView from "./GraphicsView";
// --- probability ---
import ProbabilityPanel from "./ProbabilityPanel";
// --- /probability ---
// --- dynamics ---
import ProtocolPanel from "./ProtocolPanel";
// --- sheet ---
import SheetPanel from "./SheetPanel";
import TablePanel from "./TablePanel";
import ToolsPanel from "./ToolsPanel";

// --- 3d --- three.js lastes først når 3D-panelet vises.
const SpaceView = lazy(() => import("./SpaceView"));

/** Smaleste panel, i piksler. */
const MIN_WIDTH = 240;
const KEY_STEP = 24;

// --- vinkler ---
/** Paneler der det regnes med vinkler. Kalkulatoren har egne knapper for enheten. */
const ANGLED: PanelId[] = ["algebra", "cas", "sheet", "table"];

/** Merket står i hvert panel som regner; vises ingen av dem, i det første grafikkpanelet. */
function badged(panel: PanelId) {
  if (ANGLED.includes(panel)) return true;
  if (panels().some((p) => ANGLED.includes(p))) return false;
  return panel === panels().find((p) => p.startsWith("graphics"));
}
// --- /vinkler ---

function Content(props: { panel: PanelId }) {
  return (
    <Switch fallback={<p class="hint">{t("panel.later")}</p>}>
      <Match when={props.panel === "algebra"}>
        <AlgebraPanel />
      </Match>
      <Match when={props.panel === "tools"}>
        <ToolsPanel />
      </Match>
      {/* --- probability --- */}
      <Match when={props.panel === "probability"}>
        <ProbabilityPanel />
      </Match>
      {/* --- /probability --- */}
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
      {/* --- dynamics --- */}
      <Match when={props.panel === "protocol"}>
        <ProtocolPanel />
      </Match>
      {/* --- sheet --- */}
      <Match when={props.panel === "sheet"}>
        <SheetPanel />
      </Match>
      <Match when={props.panel === "table"}>
        <TablePanel />
      </Match>
      {/* --- 3d --- */}
      <Match when={props.panel === "graphics3d"}>
        <SpaceView />
      </Match>
    </Switch>
  );
}

function Splitter(props: { left: PanelId; right: PanelId }) {
  let element!: HTMLDivElement;
  let start: { x: number; left: number; right: number } | undefined;

  const widths = () => ({
    left: (element.previousElementSibling as HTMLElement).offsetWidth,
    right: (element.nextElementSibling as HTMLElement).offsetWidth,
  });

  /** Flytt skillet `delta` piksler; summen av de to vektene er uendret. */
  function resize(from: { left: number; right: number }, delta: number) {
    const total = from.left + from.right;
    if (total < 2 * MIN_WIDTH) return;
    const left = Math.min(total - MIN_WIDTH, Math.max(MIN_WIDTH, from.left + delta));
    const sum = weight(props.left) + weight(props.right);
    setWeights((all) => ({
      ...all,
      [props.left]: (sum * left) / total,
      [props.right]: (sum * (total - left)) / total,
    }));
  }

  return (
    <div
      ref={element}
      class="splitter"
      role="separator"
      tabindex="0"
      aria-orientation="vertical"
      aria-label={t("panel.resize")}
      aria-valuenow={Math.round((100 * weight(props.left)) / (weight(props.left) + weight(props.right)))}
      aria-valuemin="0"
      aria-valuemax="100"
      onPointerDown={(event) => {
        element.setPointerCapture(event.pointerId);
        start = { x: event.clientX, ...widths() };
      }}
      onPointerMove={(event) => start && resize(start, event.clientX - start.x)}
      onLostPointerCapture={() => (start = undefined)}
      onKeyDown={(event) => {
        const step = { ArrowLeft: -KEY_STEP, ArrowRight: KEY_STEP }[event.key];
        if (!step) return;
        event.preventDefault();
        resize(widths(), step);
      }}
    />
  );
}

export default function Workspace() {
  return (
    <main class="workspace">
      <Show when={panels().length > 0} fallback={<p class="hint">{t("panel.empty")}</p>}>
        <For each={panels()}>
          {(panel, index) => (
            <>
              <Show when={index() > 0}>
                <Splitter left={panels()[index() - 1]} right={panel} />
              </Show>
              <section
                class={`panel panel-${panel}`}
                style={{ flex: `${weight(panel)} 1 0px` }}
                aria-label={t(`panel.${panel}`)}
              >
                <h2>{t(`panel.${panel}`)}</h2>
                {/* --- vinkler --- */}
                <Show when={badged(panel)}>
                  <AngleBadge />
                </Show>
                <Content panel={panel} />
              </section>
            </>
          )}
        </For>
      </Show>
    </main>
  );
}
