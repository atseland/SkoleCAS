// Kortene for det aktive arbeidsområdet: fast bredde for panelene, og grafikken tar resten.
import { createEffect, createSignal, For, lazy, Match, on, onCleanup, onMount, Show, Switch } from "solid-js";
import { t, type Key } from "../i18n";
import { ANALYSIS_ICONS } from "../objectActions";
import { setSorting, sorting, type Sorting } from "../sorting";
import ContextMenu, { type MenuItem } from "./ContextMenu";
import { keyboardOpen } from "../keyboard";
import { objects } from "../state";
import { closeProperties, propertiesFor, setPropertiesFor } from "../selection";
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
import Formula from "./Formula";
import MathKeyboard from "./MathKeyboard";
import SettingsProperties, { propertiesTitle } from "./SettingsProperties";
import Panelhode from "./Panelhode";
import Splitter from "./Splitter";
import AlgebraPanel from "./AlgebraPanel";
import AngleBadge from "./AngleBadge";
import CalculatorPanel from "./CalculatorPanel";
import CasPanel from "./CasPanel";
import GraphicsView from "./GraphicsView";
import ProbabilityPanel from "./ProbabilityPanel";
import ProtocolPanel from "./ProtocolPanel";
import SheetPanel from "./SheetPanel";
import TablePanel from "./TablePanel";

// three.js lastes først når 3D-panelet vises.
const SpaceView = lazy(() => import("./SpaceView"));
// CodeMirror og Ruff lastes først når Python-panelet vises, og Pyodide startes først da.
const PythonPanel = lazy(() => import("./PythonPanel"));

function Content(props: { panel: PanelId }) {
  return (
    <Switch fallback={<p class="hint">{t("panel.later")}</p>}>
      <Match when={props.panel === "algebra"}>
        {/* Utforsk finnes bare i 3D (til 3D får CAS-panelet, bølge 3 i docs/en-flate.md). Den beholder
            teksten og valget mens Verditabell eller Egenskaper er åpen. */}
        <div class="panel-slot" hidden={drill() !== undefined}>
          <AlgebraPanel />
        </div>
        <Show when={drill() === "table"}>
          <TablePanel />
        </Show>
        <Show when={drill() === "protocol"}>
          <ProtocolPanel />
        </Show>
        <Show when={drill() === "properties" && propertiesFor()} keyed>
          {(ids) => <SettingsProperties ids={ids} onClose={closeProperties} />}
        </Show>
      </Match>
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
  sort: "M4 6h11M4 12h8M4 18h5M18 5v14M14.5 15.5 18 19l3.5-3.5",
  table: ANALYSIS_ICONS.table,
  protocol: "M10 6h10M10 12h10M10 18h10M4 5l1.5-1v4M4 12h2l-2 3h2",
  graphics: "M3 4h18v16H3zM6 16c3-8 5-8 6-4s3 4 6-4",
};
const Glyph = (props: { d: string }) => (
  <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
    <path d={props.d} />
  </svg>
);

/** Sorteringsknappen i Utforsk-hodet: Rekkefølge, Type eller Avhengighet. */
function SortButton() {
  const [menu, setMenu] = createSignal<{ x: number; y: number }>();
  const label = () => t(`sort.${sorting()}`);
  const choice = (mode: Sorting | "dependency", help: Key, disabled = false): MenuItem => ({
    label: t(`sort.${mode}`),
    detail: help ? t(help) : undefined,
    checked: sorting() === mode,
    disabled,
    run: () => mode !== "dependency" && setSorting(mode),
  });
  return (
    <>
      <button
        type="button"
        class="ikonknapp"
        aria-haspopup="menu"
        aria-expanded={menu() !== undefined}
        aria-pressed={menu() !== undefined}
        aria-label={t("sort.button", { mode: label() })}
        title={t("sort.button", { mode: label() })}
        onClick={(e) => {
          e.currentTarget.focus();
          const box = e.currentTarget.getBoundingClientRect();
          setMenu({ x: box.right - 330, y: box.bottom + 4 });
        }}
      >
        <Glyph d={ICON.sort} />
      </button>
      <Show when={menu()}>
        {(at) => (
          <ContextMenu
            {...at()}
            label={t("sort.label")}
            sections={[
              {
                heading: t("sort.by"),
                items: [
                  choice("order", "sort.order.help"),
                  choice("type", "sort.type.help"),
                  // Motoren gir ikke hva et objekt bygger på ennå.
                  { ...choice("dependency", "sort.dependency.help", true), detail: t("sort.dependency.later") },
                ],
              },
            ]}
            onClose={() => setMenu(undefined)}
          />
        )}
      </Show>
    </>
  );
}

/** Panelhodet for panelene som har ett; grafikken og Python har ingen (tittelen er bare for skjermlesere). */
function Header(props: { panel: PanelId }) {
  const algebra = () => props.panel === "algebra";
  const cas = () => props.panel === "cas";
  // Det som er åpnet inne i panelet: alt fra Utforsk (3D), og Verditabell og Steg for steg i CAS.
  const opened = () => (algebra() || cas() ? drill() : undefined);
  const properties = () => (algebra() && drill() === "properties" ? propertiesFor() : undefined);
  const title = () => {
    const ids = properties();
    if (ids) return propertiesTitle(ids);
    return opened() ? t(`panel.${opened()!}`) : t(`panel.${props.panel}`);
  };
  const shown = () => {
    const ids = properties();
    return ids?.length === 1 ? objects().find((o) => o.id === ids[0]) : undefined;
  };
  return (
    <Panelhode
      title={title()}
      subtitle={<Show when={shown()}>{(o) => <Formula latex={o().latex} text={o().text} />}</Show>}
      back={
        opened()
          ? {
              label: t(`panel.${algebra() ? "algebra" : "cas"}`),
              onClick: () => (drill() === "properties" ? closeProperties() : setDrill(undefined)),
            }
          : undefined
      }
    >
      <Show when={["algebra", "cas", "sheet"].includes(props.panel)}>
        <AngleBadge />
      </Show>
      {/* Hele verditabellen (flere funksjoner og Punkter) og Steg for steg vises i stedet for loggen. */}
      <Show when={!opened() && cas()}>
        <button type="button" class="tekstknapp" aria-pressed="false" onClick={() => setDrill("table")}>
          <Glyph d={ICON.table} />
          {t("panel.table")}
        </button>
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
      <Show when={algebra() && !drill()}>
        <SortButton />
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

const HEADED: PanelId[] = ["algebra", "cas", "sheet"];
/** 3D-kortet har sitt eget hode (tittel, «Se fra» og «Verktøy»), tegnet i SpaceView. */
const OWN_HEADER: PanelId[] = ["graphics3d"];

export default function Workspace() {
  // Egenskapene hører til visningen i Utforsk eller en dialog; en gammel forespørsel følger ikke med videre.
  createEffect(() => {
    if (drill() !== "properties" && panels().includes("algebra")) setPropertiesFor(undefined);
  });
  createEffect(on(app, () => setPropertiesFor(undefined), { defer: true }));
  // Fast bredde bare når et annet panel deler plassen; ellers fyller panelet flaten.
  const fixed = (panel: PanelId) => (panels().length > 1 ? widthOf(panel) : undefined);
  const grid = (panel: PanelId) => panel === "graphics" || panel === "graphics3d";
  let main!: HTMLElement;
  const [room, setRoom] = createSignal(0);
  onMount(() => {
    const watch = new ResizeObserver(() => setRoom(main.clientWidth - 24 - 12));
    watch.observe(main);
    onCleanup(() => watch.disconnect());
  });
  return (
    <main class="workspace kropp" ref={main}>
      <For each={panels()}>
        {(panel) => (
          <section
            id={`panel-${panel}`}
            class={`panel panel-${panel}`}
            classList={{ "panel-fast": fixed(panel) !== undefined }}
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
            <Show when={keyboardOpen() && !graphicsShown() && panel === panels()[panels().length - 1]}>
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
