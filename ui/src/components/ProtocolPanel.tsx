// Konstruksjonsforklaringen: stegene i avhengighetsrekkefølge, avspilling i grafikkfeltet,
// stoppunkter, eksport og utskrift. Stegene og tekstene lages i Rust.
import { createMemo, createResource, createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { Portal } from "solid-js/web";
import { a11yApi, announce } from "../a11y";
import { protocolApi, type ProtocolStep } from "../dynamicsApi";
import { language, t } from "../i18n";
import { prefsApi } from "../prefsApi";
import { change, fail, revision } from "../state";
import { inform } from "../toast";
import { printPage } from "../transport";
import Formula from "./Formula";
import Icon from "./Icon";
import { ResultFormula } from "./ResultLines";

/** Hvor lenge hvert steg står under avspilling. */
const STEP_MS = 900;

function Table(props: {
  steps: ProtocolStep[];
  current: number;
  onGo?: (nr: number) => void;
  onBreakpoint?: (step: ProtocolStep, on: boolean) => void;
}) {
  return (
    <table class="protocol-table">
      <caption class="visually-hidden">{t("panel.protocol")}</caption>
      <thead>
        <tr>
          <th scope="col">{t("protocol.nr")}</th>
          <th scope="col">{t("protocol.name")}</th>
          <th scope="col">{t("protocol.definition")}</th>
          <th scope="col">{t("protocol.value")}</th>
          <Show when={props.onBreakpoint}>
            <th scope="col">{t("protocol.breakpoint")}</th>
          </Show>
        </tr>
      </thead>
      <tbody>
        <For each={props.steps}>
          {(step) => (
            <tr
              data-step={step.nr}
              classList={{ current: step.nr === props.current, later: step.nr > props.current }}
              aria-current={step.nr === props.current ? "step" : undefined}
            >
              <td>
                <Show when={props.onGo} fallback={step.nr}>
                  <button
                    type="button"
                    class="step-number"
                    aria-label={t("protocol.goTo", { nr: step.nr, name: step.name })}
                    onClick={() => props.onGo!(step.nr)}
                  >
                    {step.nr}
                  </button>
                </Show>
              </td>
              <th scope="row">
                <Icon name={step.icon} />
                <span>{step.name}</span>
              </th>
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
                <td>
                  <input
                    type="checkbox"
                    aria-label={t("protocol.breakpointFor", { name: step.name })}
                    checked={step.breakpoint}
                    onChange={(e) => props.onBreakpoint!(step, e.currentTarget.checked)}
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
  const before = document.activeElement;
  onMount(() => {
    view.querySelector("button")?.focus();
    // Utskriftsvisningen dekker appen, så resten tas ut av tastaturrekkefølgen.
    const others = [...document.querySelectorAll<HTMLElement>(".app > :not(.print-view)")].filter(
      (e) => !e.inert && !e.contains(view),
    );
    others.forEach((e) => (e.inert = true));
    onCleanup(() => others.forEach((e) => (e.inert = false)));
  });
  onCleanup(() => before instanceof HTMLElement && before.isConnected && before.focus());
  return (
    <Portal mount={document.querySelector(".app") ?? document.body} ref={(e) => (e.className = "print-view")}>
      <div
        ref={view}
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
          <button type="button" onClick={props.onClose}>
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
  const [found] = createResource(
    () => revision() + 1,
    () => protocolApi.read().catch((reason) => (fail(reason), undefined)),
  );
  const steps = () => found.latest?.steps ?? [];
  const current = () => found.latest?.current ?? steps().length;
  const [onlyBreakpoints, setOnlyBreakpoints] = createSignal(false);
  const [timer, setTimer] = createSignal<ReturnType<typeof setInterval>>();
  const [printing, setPrinting] = createSignal(false);
  const breakpoints = createMemo(() => steps().filter((s) => s.breakpoint).map((s) => s.nr));

  /** Steget neste eller forrige knapp går til. */
  function neighbour(from: number, direction: 1 | -1): number {
    const last = steps().length;
    if (onlyBreakpoints() && breakpoints().length > 0) {
      const stops = [0, ...breakpoints(), last];
      const found = direction > 0 ? stops.find((s) => s > from) : stops.reverse().find((s) => s < from);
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
    const shown = steps()[target - 1];
    if (!shown) return announce(t("protocol.empty0"));
    try {
      const [said] = await a11yApi.describe([shown.id]);
      announce(`${t("protocol.stepOf", { nr: target, count: steps().length })}. ${said ?? shown.name}`);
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
    stop();
    if (found.latest?.current != null) void change(protocolApi.show(null));
  });

  async function breakpoint(step: ProtocolStep, on: boolean) {
    await change(prefsApi.setProps([step.id], { breakpoint: on }));
  }

  async function save(format: "markdown" | "html") {
    try {
      const { done } = await protocolApi.save(format, language());
      if (done) inform(t("protocol.saved"));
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
    void go(next).then(() =>
      (event.currentTarget as HTMLElement | null)
        ?.querySelector<HTMLElement>(`[data-step="${Math.max(1, next)}"] button`)
        ?.focus(),
    );
  }

  const button = (label: string, symbol: string, run: () => void, disabled = false) => (
    <button
      type="button"
      class="icon-button"
      aria-label={label}
      title={label}
      disabled={disabled}
      onClick={() => {
        stop();
        run();
      }}
    >
      <span aria-hidden="true">{symbol}</span>
    </button>
  );

  return (
    <div class="panel-body protocol">
      <Show when={steps().length > 0} fallback={<p class="hint">{t("protocol.empty")}</p>}>
        <div class="protocol-nav" role="group" aria-label={t("protocol.navigation")}>
          {button(t("protocol.first"), "⏮", () => void go(0), current() === 0)}
          {button(t("protocol.previous"), "◀", () => void go(neighbour(at(), -1)), current() === 0)}
          <button
            type="button"
            class="icon-button"
            aria-label={t(timer() ? "protocol.pause" : "protocol.play")}
            title={t(timer() ? "protocol.pause" : "protocol.play")}
            onClick={play}
          >
            <Icon name={timer() ? "pause" : "play"} />
          </button>
          {button(t("protocol.next"), "▶", () => void go(neighbour(at(), 1)), current() === steps().length)}
          {button(t("protocol.last"), "⏭", () => void go(steps().length), current() === steps().length)}
          <span class="protocol-position">
            {t("protocol.stepOf", { nr: current(), count: steps().length })}
          </span>
          <label>
            <input
              type="checkbox"
              checked={onlyBreakpoints()}
              onChange={(e) => setOnlyBreakpoints(e.currentTarget.checked)}
            />
            {t("protocol.onlyBreakpoints")}
          </label>
        </div>
        <div class="protocol-scroll scroll" tabindex="0" role="region" aria-label={t("protocol.steps")} onKeyDown={keys}>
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
        <div class="protocol-export" role="group" aria-label={t("protocol.export")}>
          <button type="button" onClick={() => void save("markdown")}>
            {t("protocol.markdown")}
          </button>
          <button type="button" onClick={() => void save("html")}>
            {t("protocol.html")}
          </button>
          <button type="button" onClick={() => setPrinting(true)}>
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
