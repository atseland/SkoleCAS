// Konstruksjonsforklaringen: stegene i avhengighetsrekkefølge, avspilling i grafikkfeltet,
// stoppunkter, eksport og utskrift. Stegene og tekstene lages i Rust.
import { createDeferred, createMemo, createSignal, For, onCleanup, Show } from "solid-js";
import { Portal } from "@solidjs/web";
import { a11yApi, announce } from "../a11y";
import { protocolApi, type ProtocolStep } from "../dynamicsApi";
import { language, t } from "../i18n";
import { api } from "../api";
import { itemAt } from "../arrays";
import { change, fail, revision } from "../state";
import { inform } from "../toast";
import { printPage } from "../transport";
import Formula from "./Formula";
import { ResultFormula } from "./ResultLines";
import { useCover } from "../cover";

/** Hvor lenge hvert steg står under avspilling. */
const STEP_MS = 900;

function Table(props: {
  steps: ProtocolStep[];
  current: number;
  onGo?: (nr: number) => void;
  onBreakpoint?: (step: ProtocolStep, on: boolean) => void;
}) {
  return (
    <table class="tabell protocol-table">
      <caption class="visually-hidden">{t("panel.protocol")}</caption>
      <thead>
        <tr>
          <th scope="col" class="tall">
            {t("protocol.nr")}
          </th>
          <th scope="col">{t("protocol.name")}</th>
          <th scope="col">{t("protocol.definition")}</th>
          <th scope="col">{t("protocol.value")}</th>
          <Show when={props.onBreakpoint}>
            <th scope="col" class="stopp">
              {t("protocol.breakpoint")}
            </th>
          </Show>
        </tr>
      </thead>
      <tbody>
        <For each={props.steps}>
          {(step) => (
            <tr
              data-step={step.nr}
              class={{ current: step.nr === props.current, later: step.nr > props.current }}
              aria-current={step.nr === props.current ? "step" : undefined}
            >
              <td class="tall">
                <Show when={props.onGo} fallback={step.nr}>
                  <button
                    type="button"
                    class="step-number"
                    aria-label={t("protocol.goTo", { nr: step.nr, name: step.name })}
                    onClick={() => props.onGo?.(step.nr)}
                  >
                    {step.nr}
                  </button>
                </Show>
              </td>
              <th scope="row">{step.name}</th>
              <td>
                <Formula latex={step.latex} text={step.definition} />
              </td>
              <td>
                <Show when={step.value}>
                  {(line) => (
                    <Show
                      when={line().sign === "approx"}
                      fallback={<Formula latex={line().value.latex} text={line().value.text} />}
                    >
                      <ResultFormula line={line()} />
                    </Show>
                  )}
                </Show>
              </td>
              <Show when={props.onBreakpoint}>
                <td class="stopp">
                  <input
                    type="checkbox"
                    aria-label={t("protocol.breakpointFor", { name: step.name })}
                    checked={step.breakpoint}
                    onChange={(e) => props.onBreakpoint?.(step, e.currentTarget.checked)}
                  />
                </td>
              </Show>
            </tr>
          )}
        </For>
      </tbody>
    </table>
  );
}

function Print(props: { steps: ProtocolStep[]; onClose: () => void }) {
  let view!: HTMLDivElement;
  useCover(() => view);
  return (
    <Portal mount={document.querySelector(".app") ?? document.body}>
      <div
        ref={view}
        class="print-view"
        role="dialog"
        aria-modal="true"
        aria-label={t("protocol.print")}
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
          <button type="button" onClick={() => props.onClose()}>
            {t("common.close")}
          </button>
        </div>
        <article>
          <h1>{t("panel.protocol")}</h1>
          <Table steps={props.steps} current={props.steps.length} />
        </article>
      </div>
    </Portal>
  );
}

export default function ProtocolPanel() {
  // Venter aldri: før første svar er verdien `undefined`, og under en ny henting står den forrige.
  const found = createDeferred(
    () => {
      revision();
      return protocolApi.read().catch((reason) => (fail(reason), undefined));
    },
    { loadingValue: undefined },
  );
  const steps = () => found()?.steps ?? [];
  const current = () => found()?.current ?? steps().length;
  const [onlyBreakpoints, setOnlyBreakpoints] = createSignal(false);
  const [timer, setTimer] = createSignal<ReturnType<typeof setInterval>>();
  const [printing, setPrinting] = createSignal(false);
  const breakpoints = createMemo(() =>
    steps()
      .filter((s) => s.breakpoint)
      .map((s) => s.nr),
  );

  /** Steget neste eller forrige knapp går til. */
  function neighbour(from: number, direction: 1 | -1): number {
    const last = steps().length;
    if (onlyBreakpoints() && breakpoints().length > 0) {
      const stops = [0, ...breakpoints(), last];
      const found =
        direction > 0 ? stops.find((s) => s > from) : stops.reverse().find((s) => s < from);
      return found ?? from;
    }
    return Math.min(last, Math.max(0, from + direction));
  }

  /** Steget som er bedt om sist; tastene kan komme før svaret. */
  let wanted: number | undefined;
  const at = () => wanted ?? current();

  async function go(step: number) {
    const target = Math.min(steps().length, Math.max(0, step));
    wanted = target;
    await change(protocolApi.show(target));
    if (wanted === target) wanted = undefined;
    const shown = itemAt(steps(), target - 1);
    if (!shown) return announce(t("protocol.empty0"));
    try {
      const said = itemAt(await a11yApi.describe([shown.id]), 0);
      announce(
        `${t("protocol.stepOf", { nr: target, count: steps().length })}. ${said ?? shown.name}`,
      );
    } catch (reason) {
      fail(reason);
    }
  }

  function stop() {
    clearInterval(timer());
    setTimer(undefined);
  }

  function play() {
    if (timer()) return stop();
    let next = at() >= steps().length ? 0 : at();
    void go(next);
    setTimer(
      setInterval(() => {
        next += 1;
        void go(next);
        if (next >= steps().length || breakpoints().includes(next)) stop();
      }, STEP_MS),
    );
  }

  // Når panelet lukkes, vises hele konstruksjonen igjen.
  onCleanup(() => {
    // Bare tidsuret: signalet forsvinner med panelet, og en skriving her er en dev-feil i Solid 2.
    clearInterval(timer());
    // Noden er alt ryddet bort her (barn før eierens opprydding); den gir da siste verdi.
    if (found()?.current != null) void change(protocolApi.show(null));
  });

  async function breakpoint(step: ProtocolStep, on: boolean) {
    await change(api.updateObject(step.id, { breakpoint: on }));
  }

  async function save(format: "markdown" | "html") {
    try {
      const { done } = await protocolApi.save(format, language());
      if (done) inform(() => t("protocol.saved"));
    } catch (reason) {
      fail(reason);
    }
  }

  function keys(event: KeyboardEvent) {
    // Avkrysningsboksene bruker piltastene selv ikke; knappene i tabellen gjør det.
    const steps_ = steps().length;
    const target = {
      ArrowUp: () => neighbour(at(), -1),
      ArrowDown: () => neighbour(at(), 1),
      Home: () => 0,
      End: () => steps_,
    }[event.key];
    if (!target) return;
    event.preventDefault();
    stop();
    const next = target();
    // Hentes før svaret: Solid 2 tar bort `currentTarget` når hendelsen er ferdig sendt.
    const table = event.currentTarget as HTMLElement | null;
    void go(next).then(() =>
      table?.querySelector<HTMLElement>(`[data-step="${Math.max(1, next)}"] button`)?.focus(),
    );
  }

  const button = (label: string, icon: string, run: () => void, disabled = false) => (
    <button
      type="button"
      class="ikonknapp kant"
      aria-label={label}
      title={label}
      disabled={disabled}
      onClick={() => {
        stop();
        run();
      }}
    >
      <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
        <path d={icon} />
      </svg>
    </button>
  );

  return (
    <div class="panel-body protocol">
      <Show when={steps().length > 0} fallback={<p class="hint">{t("protocol.empty")}</p>}>
        <div class="verktoyrad protocol-nav" role="group" aria-label={t("protocol.navigation")}>
          {button(t("protocol.first"), "M17 6l-6 6 6 6M7 6v12", () => void go(0), current() === 0)}
          {button(
            t("protocol.previous"),
            "M15 6l-6 6 6 6",
            () => void go(neighbour(at(), -1)),
            current() === 0,
          )}
          <button type="button" class="tekstknapp primar" onClick={play}>
            <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
              <path d={timer() ? "M9 5v14M15 5v14" : "M8 5v14l11-7z"} />
            </svg>
            {t(timer() ? "protocol.pause" : "protocol.play")}
          </button>
          {button(
            t("protocol.next"),
            "m9 6 6 6-6 6",
            () => void go(neighbour(at(), 1)),
            current() === steps().length,
          )}
          {button(
            t("protocol.last"),
            "m7 6 6 6-6 6M17 6v12",
            () => void go(steps().length),
            current() === steps().length,
          )}
          <span class="mono protocol-position" aria-live="polite">
            {t("protocol.stepOf", { nr: current(), count: steps().length })}
          </span>
          <label class="avkryss">
            <input
              type="checkbox"
              checked={onlyBreakpoints()}
              onChange={(e) => setOnlyBreakpoints(e.currentTarget.checked)}
            />
            {t("protocol.onlyBreakpoints")}
          </label>
        </div>
        <div
          class="protocol-scroll scroll"
          tabindex="0"
          role="region"
          aria-label={t("protocol.steps")}
          onKeyDown={keys}
        >
          <Table
            steps={steps()}
            current={current()}
            onGo={(nr) => {
              stop();
              void go(nr);
            }}
            onBreakpoint={(step, on) => void breakpoint(step, on)}
          />
        </div>
        <div class="knapperad protocol-export" role="group" aria-label={t("protocol.export")}>
          <button type="button" class="tekstknapp kant" onClick={() => void save("markdown")}>
            {t("protocol.markdown")}
          </button>
          <button type="button" class="tekstknapp kant" onClick={() => void save("html")}>
            {t("protocol.html")}
          </button>
          <button
            type="button"
            class="tekstknapp kant"
            onClick={(event) => {
              // WebKit gir ikke knapper fokus ved klikk; utskriften skal gi fokus tilbake hit.
              event.currentTarget.focus();
              setPrinting(true);
            }}
          >
            {t("protocol.print")}
          </button>
        </div>
      </Show>
      <Show when={printing()}>
        <Print steps={steps()} onClose={() => setPrinting(false)} />
      </Show>
    </div>
  );
}
