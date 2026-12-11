// «Neste steg»-knappene. Under en rad fører de svaret videre; under inntastingen virker de på det
// som er skrevet. «Flere» åpner radens meny (`CasCtx.moreItems`), som CasPanel tegner.
import { For, Show } from "solid-js";
import { type CasMode } from "../api";
import { t } from "../i18n";
import { isDataset, openRegression } from "../regression";
import { documentState } from "../state";
import { PRIMARY, type CasCtx } from "./CasController";
import { ariaBool } from "../aria";

export default function CasNextSteps(props: {
  ctx: CasCtx;
  row: number;
  saved: boolean;
  figure?: boolean;
  /** Objektet raden eier; er det et datasett, tilbys «Regresjon …» (inngang B). */
  object?: number;
}) {
  // oxlint-disable-next-line solid/reactivity -- `ctx` er samme objekt så lenge CAS-panelet lever
  const ctx = props.ctx;
  const label = (mode: CasMode) =>
    props.saved && mode === "solve" ? t("cas.next.solve") : ctx.modeLabel(mode);
  const go = (mode: CasMode) =>
    props.saved ? ctx.next(props.row, mode) : ctx.run(props.row, mode, false);
  return (
    <div
      class="nestesteg"
      role="group"
      aria-label={t("cas.next", { row: props.row })}
      // Markøren blir stående i raden når en knapp klikkes.
      onPointerDown={(e) => e.preventDefault()}
      onMouseDown={(e) => e.preventDefault()}
    >
      {/* En figurrad regnes ikke videre på: bare «Flere», med objektvalgene. */}
      <For keyed={false} each={props.figure ? [] : PRIMARY}>
        {(mode) => (
          <button type="button" class="tekstknapp kant" onClick={() => go(mode())}>
            {label(mode())}
          </button>
        )}
      </For>
      <Show when={props.saved && documentState().surface === "plane" && isDataset(props.object)}>
        <button type="button" class="tekstknapp kant" onClick={() => openRegression(props.object)}>
          {t("cas.next.regression")}
        </button>
      </Show>
      <button
        type="button"
        class="tekstknapp"
        aria-haspopup="menu"
        aria-expanded={ariaBool(ctx.more()?.row === props.row)}
        onClick={(e) => {
          const box = e.currentTarget.getBoundingClientRect();
          ctx.setMore({ x: box.left, y: box.bottom + 4, row: props.row, opener: e.currentTarget });
        }}
      >
        {t("cas.more")}
        <svg class="ik ik-s" viewBox="0 0 24 24" aria-hidden="true">
          <path d="m6 9 6 6 6-6" />
        </svg>
      </button>
    </div>
  );
}
