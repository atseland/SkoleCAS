// Fordeling, parametre og intervall til venstre; graf eller tabell til høyre.
import { createEffect, createMemo, createSignal, createUniqueId, For, Index, Show } from "solid-js";
// --- flyt ---
import { documentEpoch } from "../documentScope";
import { arrowNav } from "../focus";
import { t, type Key } from "../i18n";
import {
  commit,
  DISTRIBUTIONS,
  MODES,
  preview,
  probabilityApi,
  setParameter,
  settings,
  settle,
  setView,
  view,
  type Computed,
  type Distribution,
  type Mode,
  type Parameter,
  type Settings,
  fieldErrorText,
} from "../probability";
import { fail, revision } from "../state";
import ProbabilityChart from "./ProbabilityChart";
import ProbabilityTable from "./ProbabilityTable";

const MODE_LABEL: Record<Mode, string> = {
  left: "P(X ≤ b)",
  between: "P(a ≤ X ≤ b)",
  right: "P(X ≥ a)",
};

/** Grensene modusen bruker. */
const used = (mode: Mode): ("a" | "b")[] =>
  mode === "left" ? ["b"] : mode === "right" ? ["a"] : ["a", "b"];

const numeric = (text: string) => {
  const value = Number(text.trim());
  return text.trim() !== "" && Number.isFinite(value) ? value : undefined;
};

export default function ProbabilityDistribution() {
  const s = () => settings() as Settings;
  const [computed, setComputed] = createSignal<Computed>();
  /** Feilen og merknaden fra sist grensene ble løst fra en sannsynlighet. */
  const [solveError, setSolveError] = createSignal<string>();
  const [inexact, setInexact] = createSignal(false);
  const ids = { error: createUniqueId(), solve: createUniqueId(), result: createUniqueId() };
  let target: HTMLInputElement | undefined;
  let latest = 0;

  createEffect(() => {
    const current = s();
    revision();
    const own = ++latest;
    probabilityApi.compute(current).then((reply) => own === latest && setComputed(reply), fail);
  });

  const result = () => computed()?.result ?? undefined;
  const error = () => computed()?.error ?? undefined;
  // --- flyt --- Mens en verdi er ugyldig, står grafen og grensene fra sist alt var gyldig.
  const lastValid = createMemo<Computed | undefined>((last) => {
    const now = computed();
    if (!now || now.result) return now;
    return last?.distribution === now.distribution ? last : now;
  });
  const drawn = () => lastValid()?.result ?? undefined;
  const stale = () => !result() && drawn() !== undefined;
  /** Står feilen ved et av feltene her? */
  const placed = (field: string) =>
    params().some((p) => p.key === field) || (used(s().mode) as string[]).includes(field);

  /** Lagre en endring brukeren har gjort; merknader fra forrige løsning gjelder ikke lenger. */
  function change(next: Settings) {
    // Et avvist tall skal ikke bli stående i sannsynlighetsfeltet.
    if (target && solveError() !== undefined) target.value = probabilityText();
    setSolveError(undefined);
    setInexact(false);
    commit(next);
  }

  const choose = (distribution: Distribution) =>
    change({ ...s(), distribution, a: "", b: "", normalApproximation: false });

  /** Det en løsning bygger på, utenom grensene den skal finne. */
  const basis = (x: Settings) => JSON.stringify([x.distribution, x.mode, x.params[x.distribution]]);

  async function solve(text: string): Promise<void> {
    if (text.trim() === "") return;
    const asked = s();
    const born = documentEpoch();
    try {
      const reply = await probabilityApi.compute(asked, text);
      // --- flyt --- Innstillingene kan være endret mens det ble regnet.
      if (born !== documentEpoch()) return;
      const now = s();
      // Er grensene skrevet om, gjelder det brukeren skrev sist.
      if (now.a !== asked.a || now.b !== asked.b) return;
      if (basis(now) !== basis(asked)) return solve(text);
      const solved = reply.result?.solved ? reply.result : undefined;
      if (!solved) {
        setSolveError(reply.error ? fieldErrorText(reply.error) : undefined);
        return;
      }
      const bounds = Object.fromEntries(used(now.mode).map((k) => [k, solved[k].text]));
      change({ ...now, ...bounds });
      setComputed(reply);
      setInexact(solved.inexact);
      // Feltet viser sannsynligheten grensene faktisk gir, også når den er uendret.
      if (target) target.value = solved.probabilityText;
    } catch (reason) {
      fail(reason);
    }
  }

  const boundText = (key: "a" | "b") => s()[key] || drawn()?.[key].text || "";

  /** Flytt en grense ett steg. */
  function nudge(key: "a" | "b", direction: number) {
    const outcome = drawn();
    if (!outcome) return;
    const from = numeric(s()[key]) ?? outcome[key].value;
    if (from === null || from === undefined) return;
    const step = outcome[key].step;
    const decimals = Math.max(0, Math.ceil(-Math.log10(step)) + 2);
    let value = Number((from + direction * step).toFixed(Math.min(12, decimals)));
    if (s().mode === "between") {
      const other = key === "a" ? "b" : "a";
      const limit = numeric(s()[other]) ?? outcome[other].value;
      if (limit !== null && limit !== undefined) {
        value = key === "a" ? Math.min(value, limit) : Math.max(value, limit);
      }
    }
    // Den andre grensen skrives også ned, så den ikke følger standardverdien.
    const both = Object.fromEntries(used(s().mode).map((k) => [k, boundText(k)]));
    change({ ...s(), ...both, [key]: String(value) });
  }

  const parameterText = (p: Parameter) => s().params[s().distribution]?.[p.key] ?? p.text;
  const invalid = (field: string) => error()?.field === field;
  const describedBy = (field: string) => (invalid(field) ? ids.error : undefined);
  const params = () => (computed()?.distribution === s().distribution ? computed()!.params : []);
  const discrete = () => computed()?.discrete ?? false;
  const shownView = () => (discrete() ? view() : "chart");
  // Feltene skrives bare når teksten faktisk endres; ellers ville et svar fra motoren kunne
  // overskrive det brukeren holder på å skrive.
  const probabilityText = createMemo(() => result()?.probabilityText ?? "");

  /** Kommandoen som gir samme verdi i algebrafeltet, når intervallet har en. */
  const command = () => {
    const outcome = result();
    const names: Record<Distribution, string> = {
      binomial: "Binomisk",
      hypergeometric: "Hypergeometrisk",
      poisson: "Poisson",
      normal: "Normal",
      uniform: "Uniform",
      exponential: "Eksponential",
      studentT: "TFordeling",
      chiSquared: "Kjikvadrat",
    };
    if (!outcome || s().mode !== "left" || computed()?.distribution !== s().distribution) return;
    const args = [...params().map(parameterText), outcome.b.text];
    return `${names[s().distribution]}(${args.join(", ")}, sann)`;
  };

  return (
    <div class="probability-layout">
      <div class="probability-controls">
        <div class="probability-field">
          <label for="probability-distribution">{t("probability.distribution")}</label>
          <select
            id="probability-distribution"
            value={s().distribution}
            onChange={(e) => choose(e.currentTarget.value as Distribution)}
          >
            <For each={DISTRIBUTIONS}>
              {(id) => (
                <option value={id} selected={id === s().distribution}>
                  {t(`probability.distribution.${id}`)}
                </option>
              )}
            </For>
          </select>
        </div>

        <fieldset>
          <legend>{t("probability.parameters")}</legend>
          <Index each={params()}>
            {(p) => {
              const text = createMemo(() => parameterText(p()));
              return (
                <div class="probability-parameter">
                  <label for={`probability-${p().key}`}>{p().symbol}</label>
                  <input
                    id={`probability-${p().key}`}
                    class="field"
                    type="text"
                    inputmode="decimal"
                    autocomplete="off"
                    value={text()}
                    aria-invalid={invalid(p().key)}
                    aria-describedby={describedBy(p().key)}
                    onChange={(e) => change(setParameter(s(), p().key, e.currentTarget.value))}
                  />
                  <input
                    type="range"
                    aria-label={t("probability.slider", { name: p().symbol })}
                    min={p().min}
                    max={p().max}
                    step={p().step}
                    value={p().value ?? p().min}
                    onInput={(e) => preview(setParameter(s(), p().key, e.currentTarget.value))}
                    onPointerUp={settle}
                    onBlur={settle}
                    onChange={(e) => change(setParameter(s(), p().key, e.currentTarget.value))}
                  />
                  <Show when={invalid(p().key) && error()}>
                    {(e) => (
                      <p id={ids.error} class="error" role="alert">
                        {fieldErrorText(e())}
                      </p>
                    )}
                  </Show>
                </div>
              );
            }}
          </Index>
        </fieldset>

        <fieldset>
          <legend>{t("probability.interval")}</legend>
          <div
            class="probability-segmented"
            role="group"
            aria-label={t("probability.interval")}
            onKeyDown={arrowNav}
          >
            <For each={MODES}>
              {(mode) => (
                <button
                  type="button"
                  aria-pressed={s().mode === mode}
                  onClick={() => change({ ...s(), mode })}
                >
                  {MODE_LABEL[mode]}
                </button>
              )}
            </For>
          </div>
          <div class="probability-bounds">
            <For each={used(s().mode)}>
              {(key) => {
                const text = createMemo(() => boundText(key));
                return (
                  <>
                    <label class="probability-field">
                      <span>{t(`probability.bound.${key}`)}</span>
                      <input
                        class="field"
                        type="text"
                        inputmode="decimal"
                        autocomplete="off"
                        value={text()}
                        aria-invalid={invalid(key)}
                        aria-describedby={describedBy(key)}
                        onChange={(e) => change({ ...s(), [key]: e.currentTarget.value })}
                        onKeyDown={(e) => {
                          const direction = { ArrowUp: 1, ArrowDown: -1 }[e.key];
                          if (!direction) return;
                          e.preventDefault();
                          nudge(key, direction);
                        }}
                      />
                    </label>
                    <Show when={invalid(key) && error()}>
                      {(e) => (
                        <p id={ids.error} class="error" role="alert">
                          {fieldErrorText(e())}
                        </p>
                      )}
                    </Show>
                  </>
                );
              }}
            </For>
            <label class="probability-field">
              <span>{t("probability.probability")}</span>
              <input
                ref={target}
                class="field"
                type="text"
                inputmode="decimal"
                autocomplete="off"
                value={probabilityText()}
                aria-invalid={solveError() !== undefined}
                aria-describedby={solveError() === undefined ? undefined : ids.solve}
                onChange={(e) => void solve(e.currentTarget.value)}
              />
            </label>
            <Show when={solveError()}>
              {(message) => (
                <p id={ids.solve} class="error" role="alert">
                  {message()}
                </p>
              )}
            </Show>
          </div>
          <p class="probability-help">{t(`probability.solveHint.${s().mode}`)}</p>
        </fieldset>

        {/* --- flyt --- Feil som ikke hører til et felt her. */}
        <Show when={error() && !placed(error()!.field) ? error() : undefined}>
          {(e) => (
            <p id={ids.error} class="error" role="alert">
              {fieldErrorText(e())}
            </p>
          )}
        </Show>

        <div id={ids.result} class="probability-result" aria-live="polite" aria-atomic="true">
          <Show when={result()} fallback={<p>{t("probability.noResult")}</p>}>
            {(outcome) => (
              <>
                <p class="probability-value">
                  <output>
                    {outcome().expression} = {outcome().probabilityText}
                  </output>
                </p>
                <p class="probability-help">
                  {t("probability.describe", {
                    distribution: t(`probability.distribution.${s().distribution}`),
                    expression: outcome().expression,
                    percent: outcome().percentText,
                  })}
                </p>
                <Show when={inexact()}>
                  <p class="probability-help">{t("probability.inexact")}</p>
                </Show>
                <Show when={outcome().approximation}>
                  {(approx) => (
                    <p class="probability-help">
                      {t("probability.approximation", {
                        value: approx().text,
                        mean: approx().mean,
                        deviation: approx().deviation,
                      })}
                      <Show when={!approx().reasonable}> {t("probability.approximationPoor")}</Show>
                    </p>
                  )}
                </Show>
              </>
            )}
          </Show>
        </div>

        <Show when={computed()?.moments}>
          {(m) => (
            <dl class="probability-moments">
              <div>
                <dt>{t("probability.mean")}</dt>
                <dd data-moment="mean">{m().mean}</dd>
              </div>
              <div>
                <dt>{t("probability.variance")}</dt>
                <dd data-moment="variance">{m().variance}</dd>
              </div>
              <div>
                <dt>{t("probability.deviation")}</dt>
                <dd data-moment="deviation">{m().deviation}</dd>
              </div>
            </dl>
          )}
        </Show>
        <Show when={command()}>
          {(text) => (
            <p class="probability-help">
              {t("probability.command")} <code>{text()}</code>
            </p>
          )}
        </Show>
      </div>

      <div class="probability-display" classList={{ stale: stale() }}>
        <div class="probability-toolbar">
          <div
            class="probability-segmented"
            role="group"
            aria-label={t("probability.view")}
            onKeyDown={arrowNav}
          >
            <For each={["chart", "table"] as const}>
              {(id) => (
                <button
                  type="button"
                  aria-pressed={shownView() === id}
                  disabled={id === "table" && !discrete()}
                  title={id === "table" && !discrete() ? t("probability.noTable") : undefined}
                  onClick={() => setView(id)}
                >
                  {t(`probability.view.${id}` as Key)}
                </button>
              )}
            </For>
          </div>
          <label>
            <input
              type="checkbox"
              checked={s().cumulative}
              onChange={(e) => change({ ...s(), cumulative: e.currentTarget.checked })}
            />
            {t("probability.cumulative")}
          </label>
          <Show when={discrete()}>
            <label>
              <input
                type="checkbox"
                checked={s().normalApproximation}
                onChange={(e) => change({ ...s(), normalApproximation: e.currentTarget.checked })}
              />
              {t("probability.normalApproximation")}
            </label>
          </Show>
        </div>
        <Show when={stale()}>
          <p class="probability-help probability-stale" role="status">
            {t("flow.stale")}
          </p>
        </Show>
        <Show
          when={shownView() === "chart"}
          fallback={<ProbabilityTable chart={drawn()?.chart} />}
        >
          <ProbabilityChart
            chart={drawn()?.chart}
            discrete={discrete()}
            cumulative={s().cumulative}
            describedBy={ids.result}
            onMove={(shift, direction) => {
              const keys = used(s().mode);
              nudge(keys.length === 2 && shift ? "a" : keys[keys.length - 1], direction);
            }}
          />
        </Show>
      </div>
    </div>
  );
}
