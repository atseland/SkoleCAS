// Fordeling, parametre og intervall til venstre; graf eller tabell til høyre.
import { createEffect, createMemo, createSignal, createUniqueId, For, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import { documentEpoch } from "../documentScope";
import { newest, serial } from "../queue";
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
  type BoundKey,
  type Distribution,
  type Mode,
  type Parameter,
  type Settings,
  fieldErrorText,
} from "../probability";
import { fail, revision } from "../state";
import ProbabilityChart from "./ProbabilityChart";
import ProbabilitySwitch from "./ProbabilitySwitch";
import ProbabilityTable from "./ProbabilityTable";
import { ariaBool } from "../aria";

const MODE_LABEL: Record<Mode, string> = {
  left: "P(X ≤ b)",
  between: "P(a ≤ X ≤ b)",
  right: "P(X ≥ a)",
};

/** Intervallet slik det står på valget, med kursive variabler. */
const modeFace = (mode: Mode): JSX.Element =>
  mode === "left" ? (
    <>
      <i>P</i>(<i>X</i> ≤ <i>b</i>)
    </>
  ) : mode === "right" ? (
    <>
      <i>P</i>(<i>X</i> ≥ <i>a</i>)
    </>
  ) : (
    <>
      <i>P</i>(<i>a</i> ≤ <i>X</i> ≤ <i>b</i>)
    </>
  );

/** Grensene modusen bruker. */
const used = (mode: Mode): BoundKey[] =>
  mode === "left" ? ["b"] : mode === "right" ? ["a"] : ["a", "b"];

export default function ProbabilityDistribution() {
  const s = () => settings() as Settings;
  const [computed, setComputed] = createSignal<Computed>();
  /** Feilen og merknaden fra sist grensene ble løst fra en sannsynlighet. */
  const [solveError, setSolveError] = createSignal<string>();
  const [inexact, setInexact] = createSignal(false);
  const ids = { error: createUniqueId(), solve: createUniqueId(), result: createUniqueId() };
  let target: HTMLInputElement | undefined;
  const ask = newest();

  createEffect(
    () => {
      revision();
      return s();
    },
    (current) => {
      const valid = ask();
      probabilityApi.compute(current).then((reply) => valid() && setComputed(reply), fail);
    },
  );

  const result = () => computed()?.result ?? undefined;
  const error = () => computed()?.error ?? undefined;
  // Mens en verdi er ugyldig, står grafen og grensene fra sist alt var gyldig.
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
  /** Feilen når den ikke hører til et av feltene her. */
  const looseError = () => {
    const e = error();
    return e && !placed(e.field) ? e : undefined;
  };
  const resultLabel = () => {
    const r = result();
    return r ? `${r.expression} = ${r.probabilityText}` : undefined;
  };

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
      // Innstillingene kan være endret mens det ble regnet.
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

  /** Stegene tas ett om gangen, så tette tastetrykk bygger på hverandre. */
  const nudges = serial();

  /** Flytt en grense ett steg; motoren regner steget, avrundingen og klemmingen. */
  function nudge(key: BoundKey, up: boolean) {
    const born = documentEpoch();
    void nudges(async () => {
      if (born !== documentEpoch()) return;
      const asked = s();
      const next = await probabilityApi.nudge(asked, key, up);
      const now = s();
      // Har brukeren endret noe mens det ble regnet, gjelder det brukeren gjorde.
      if (!next || born !== documentEpoch() || basis(now) !== basis(asked)) return;
      if (now.a !== asked.a || now.b !== asked.b) return;
      change({ ...now, a: next.a, b: next.b });
    }).catch(fail);
  }

  const parameterText = (p: Parameter) => s().params[s().distribution]?.[p.key] ?? p.text;
  const invalid = (field: string) => error()?.field === field;
  const describedBy = (field: string) => (invalid(field) ? ids.error : undefined);
  const params = () => {
    const shown = computed();
    return shown?.distribution === s().distribution ? shown.params : [];
  };
  const discrete = () => computed()?.discrete ?? false;
  const shownView = () => (discrete() ? view() : "chart");
  // Feltene skrives bare når teksten faktisk endres; ellers ville et svar fra motoren kunne
  // overskrive det brukeren holder på å skrive.
  const probabilityText = createMemo(() => result()?.probabilityText ?? "");

  /** Parametrene som overskrift over diagrammet: «n = 10, p = 0.5». */
  const title = () => (
    <For each={params()}>
      {(p, i) => (
        <>
          {i() > 0 && ", "}
          <i>{p.symbol}</i> = {parameterText(p)}
        </>
      )}
    </For>
  );

  /** Kommandoen som gir samme verdi i algebrafeltet, når intervallet har en. */
  const command = () =>
    computed()?.distribution === s().distribution ? (result()?.command ?? undefined) : undefined;

  /** Feltet for en grense, inne i formelen. */
  const boundField = (key: BoundKey) => {
    const text = createMemo(() => boundText(key));
    const id = `probability-bound-${key}`;
    return (
      <>
        <label class="visually-hidden" for={id}>
          {t(`probability.bound.${key}`)}
        </label>
        <input
          id={id}
          class="formelfelt"
          type="text"
          inputmode="decimal"
          autocomplete="off"
          value={text()}
          aria-invalid={ariaBool(invalid(key))}
          aria-describedby={describedBy(key)}
          onChange={(e) => change({ ...s(), [key]: e.currentTarget.value })}
          onKeyDown={(e) => {
            if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
            e.preventDefault();
            nudge(key, e.key === "ArrowUp");
          }}
        />
      </>
    );
  };

  /** Uttrykket med grensene som felt: `P(X ≤ [b]) = [sannsynlighet]`. */
  // Bare byttet modus bygger feltene på nytt; en endring av en grense beholder dem (og fokuset).
  const mode = createMemo(() => s().mode);
  const formula = () => {
    switch (mode()) {
      case "left":
        return (
          <>
            <span>
              <i>P</i>(<i>X</i> ≤
            </span>
            {boundField("b")}
            <span>) =</span>
          </>
        );
      case "right":
        return (
          <>
            <span>
              <i>P</i>(<i>X</i> ≥
            </span>
            {boundField("a")}
            <span>) =</span>
          </>
        );
      case "between":
        return (
          <>
            <span>
              <i>P</i>(
            </span>
            {boundField("a")}
            <span>
              ≤ <i>X</i> ≤
            </span>
            {boundField("b")}
            <span>) =</span>
          </>
        );
    }
  };

  /** Teksten under x-aksen. */
  const axis = () => {
    const kind = s().distribution as string;
    if (kind === "binomial" || kind === "hypergeometric") return t("probability.axis.successes");
    return kind === "poisson" ? t("probability.axis.events") : "X";
  };

  const toggle = (label: Key, pressed: boolean, choose: () => void) => (
    <button type="button" class="tekstknapp kant" aria-pressed={ariaBool(pressed)} onClick={choose}>
      {t(label)}
    </button>
  );

  return (
    <div class="probability-layout">
      <div class="probability-controls">
        <ProbabilitySwitch />
        <div class="probability-body">
          <div class="ss-seksjon">
            <label class="visually-hidden" for="probability-distribution">
              {t("probability.distribution")}
            </label>
            <span class="velg">
              <select
                id="probability-distribution"
                class="felt tekst probability-select"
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
              <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
                <path d="m6 9 6 6 6-6" />
              </svg>
            </span>
            <For keyed={false} each={params()}>
              {(p) => {
                const text = createMemo(() => parameterText(p()));
                const described = () =>
                  [`probability-about-${p().key}`, describedBy(p().key)].filter(Boolean).join(" ");
                return (
                  <div class="probability-parameter ss-param">
                    <div class="ss-etikett">
                      <label for={`probability-${p().key}`} class="mat">
                        <i>{p().symbol}</i>
                      </label>
                      <span id={`probability-about-${p().key}`} class="liten dempet">
                        {t(`probability.param.${p().key}` as Key)}
                      </span>
                    </div>
                    <input
                      id={`probability-${p().key}`}
                      class="felt liten-felt"
                      type="text"
                      inputmode="decimal"
                      autocomplete="off"
                      value={text()}
                      aria-invalid={ariaBool(invalid(p().key))}
                      aria-describedby={described()}
                      onChange={(e) => change(setParameter(s(), p().key, e.currentTarget.value))}
                    />
                    <input
                      type="range"
                      class="glider"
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
                        <p id={ids.error} class="error ss-feil" role="alert">
                          {fieldErrorText(e())}
                        </p>
                      )}
                    </Show>
                  </div>
                );
              }}
            </For>
          </div>

          <div class="ss-seksjon ss-intervall">
            <div
              class="segment ss-modus"
              role="group"
              aria-label={t("probability.interval")}
              onKeyDown={arrowNav}
            >
              <For each={MODES}>
                {(mode) => (
                  <button
                    type="button"
                    style={{ flex: mode === "between" ? "1.3 1 0" : "1 1 0" }}
                    aria-pressed={ariaBool(s().mode === mode)}
                    onClick={() => change({ ...s(), mode })}
                  >
                    <span class="mat" aria-hidden="true">
                      {modeFace(mode)}
                    </span>
                    <span class="visually-hidden">{MODE_LABEL[mode]}</span>
                  </button>
                )}
              </For>
            </div>
            <div class="ss-formelkort">
              <div class="mat ss-formel">
                {formula()}
                <label class="visually-hidden" for="probability-value">
                  {t("probability.probability")}
                </label>
                <input
                  id="probability-value"
                  ref={target}
                  class="formelfelt bred"
                  type="text"
                  inputmode="decimal"
                  autocomplete="off"
                  value={probabilityText()}
                  aria-invalid={ariaBool(solveError() !== undefined)}
                  aria-describedby={solveError() === undefined ? undefined : ids.solve}
                  onChange={(e) => void solve(e.currentTarget.value)}
                />
              </div>
              <Show when={solveError()}>
                {(message) => (
                  <p id={ids.solve} class="error" role="alert">
                    {message()}
                  </p>
                )}
              </Show>
              <Show when={invalid("a") || invalid("b")}>
                <Show when={error()}>
                  {(e) => (
                    <p id={ids.error} class="error" role="alert">
                      {fieldErrorText(e())}
                    </p>
                  )}
                </Show>
              </Show>
              <div id={ids.result} aria-live="polite" aria-atomic="true">
                <Show when={result()} fallback={<p class="liten">{t("probability.noResult")}</p>}>
                  {(outcome) => (
                    <>
                      {/* Svaret som en setning og som tekst; feltene over er for å endre det. */}
                      <p class="probability-value visually-hidden">
                        <output>
                          {outcome().expression} = {outcome().probabilityText}
                        </output>
                      </p>
                      <p class="liten">
                        {t("probability.describe", {
                          distribution: t(`probability.distribution.${s().distribution}`),
                          expression: outcome().expression,
                          percent: outcome().percentText,
                        })}{" "}
                        {t(`probability.solveHint.${s().mode}`)}
                      </p>
                      <Show when={inexact()}>
                        <p class="liten">{t("probability.inexact")}</p>
                      </Show>
                      <Show when={outcome().approximation}>
                        {(approx) => (
                          <p class="liten">
                            {t("probability.approximation", {
                              value: approx().text,
                              mean: approx().mean,
                              deviation: approx().deviation,
                            })}
                            <Show when={!approx().reasonable}>
                              {" "}
                              {t("probability.approximationPoor")}
                            </Show>
                          </p>
                        )}
                      </Show>
                    </>
                  )}
                </Show>
              </div>
            </div>
          </div>

          {/* Feil som ikke hører til et felt her. */}
          <Show when={looseError()}>
            {(e) => (
              <p id={ids.error} class="error" role="alert">
                {fieldErrorText(e())}
              </p>
            )}
          </Show>

          <Show when={computed()?.moments}>
            {(m) => (
              <details class="sammenlegg ss-momenter">
                <summary>
                  <svg class="ik ik-s" viewBox="0 0 24 24" aria-hidden="true">
                    <path d="m6 9 6 6 6-6" />
                  </svg>
                  {t("probability.moments")}
                </summary>
                <dl class="probability-moments">
                  <div>
                    <dt class="liten dempet">{t("probability.mean")}</dt>
                    <dd class="mono" data-moment="mean">
                      {m().mean}
                    </dd>
                  </div>
                  <div>
                    <dt class="liten dempet">{t("probability.variance")}</dt>
                    <dd class="mono" data-moment="variance">
                      {m().variance}
                    </dd>
                  </div>
                  <div>
                    <dt class="liten dempet">{t("probability.deviation")}</dt>
                    <dd class="mono" data-moment="deviation">
                      {m().deviation}
                    </dd>
                  </div>
                </dl>
              </details>
            )}
          </Show>
          <Show when={command()}>
            {(text) => (
              <p class="liten dempet">
                {t("probability.command")} <code>{text()}</code>
              </p>
            )}
          </Show>
        </div>
      </div>

      <div class={["probability-display", { stale: stale() }]}>
        <div class="panelhode probability-hode">
          <h2>
            <span class="mat">{title()}</span>
          </h2>
          <div class="segment" role="group" aria-label={t("probability.view")} onKeyDown={arrowNav}>
            <For each={["chart", "table"] as const}>
              {(id) => (
                <button
                  type="button"
                  aria-pressed={ariaBool(shownView() === id)}
                  disabled={id === "table" && !discrete()}
                  title={id === "table" && !discrete() ? t("probability.noTable") : undefined}
                  onClick={() => setView(id)}
                >
                  {t(`probability.view.${id}` as Key)}
                </button>
              )}
            </For>
          </div>
          {toggle("probability.cumulative", s().cumulative, () =>
            change({ ...s(), cumulative: !s().cumulative }),
          )}
          <Show when={discrete()}>
            {toggle("probability.normalApproximation", s().normalApproximation, () =>
              change({ ...s(), normalApproximation: !s().normalApproximation }),
            )}
          </Show>
        </div>
        <Show when={stale()}>
          <p class="hjelp probability-stale" role="status">
            {t("flow.stale")}
          </p>
        </Show>
        <Show when={shownView() === "chart"} fallback={<ProbabilityTable chart={drawn()?.chart} />}>
          <ProbabilityChart
            chart={drawn()?.chart}
            discrete={discrete()}
            cumulative={s().cumulative}
            describedBy={ids.result}
            label={resultLabel()}
            axis={axis()}
            onMove={(shift, direction) => {
              const keys = used(s().mode);
              nudge(keys.length === 2 && shift ? "a" : keys[keys.length - 1], direction > 0);
            }}
          />
        </Show>
      </div>
    </div>
  );
}
