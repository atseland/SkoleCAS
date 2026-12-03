// Hypotesetest: skjema, teststatistikk, p-verdi, konfidensintervall og konklusjon.
import { createMemo, createSignal, createUniqueId, For, Show } from "solid-js";
import { t, type Key } from "../i18n";
import {
  commit,
  fieldErrorText,
  probabilityApi,
  settings,
  TESTS,
  type Settings,
  type TestKind,
  type TestReply,
  type TestSettings,
} from "../probability";
import { fail } from "../state";

interface Field {
  key: string;
  label: Key;
  /** Flere linjer (datalister og tabeller). */
  area?: boolean;
  placeholder?: string;
}

const field = (key: string): Field => ({ key, label: `probability.field.${key}` as Key });
const area = (key: string, placeholder?: string): Field => ({
  ...field(key),
  area: true,
  placeholder,
});

/** Oppsummerte tall, og datalisten som kan brukes i stedet. */
const sample = (suffix: string) => [
  field(`mean${suffix}`),
  field(`s${suffix}`),
  field(`n${suffix}`),
  area(`data${suffix}`),
];

const FIELDS: Record<TestKind, Field[]> = {
  zMean: [field("mu0"), field("sigma"), field("mean"), field("n"), area("data")],
  tMean: [field("mu0"), ...sample("")],
  proportion: [field("p0"), field("successes"), field("n")],
  welch: [...sample("1"), ...sample("2")],
  chiFit: [area("observed", "18 22 20"), area("expected", "1 1 1")],
  chiIndependence: [area("table", "10 20\n20 10")],
};

const chi = (kind: TestKind) => kind === "chiFit" || kind === "chiIndependence";

export default function ProbabilityTests() {
  const s = () => settings() as Settings;
  const test = () => s().test;
  const [shown, setShown] = createSignal<{ test: string; reply: TestReply }>();
  const errorId = createUniqueId();
  /** Resultatet vises bare så lenge skjemaet er slik det var da det ble regnet ut. */
  const current = () => {
    const last = shown();
    return last && last.test === JSON.stringify(test()) ? last.reply : undefined;
  };
  const result = () => current()?.result ?? undefined;
  const error = () => current()?.error ?? undefined;

  const save = (patch: Partial<TestSettings>) => commit({ ...s(), test: { ...test(), ...patch } });
  const setField = (key: string, value: string) =>
    save({ fields: { ...test().fields, [key]: value } });

  async function run(event: SubmitEvent) {
    event.preventDefault();
    // Feltene leses fra skjemaet, så en verdi som ikke er lagret ennå, kommer med.
    const form = new FormData(event.currentTarget as HTMLFormElement);
    const fields = { ...test().fields };
    for (const { key } of FIELDS[test().kind]) fields[key] = String(form.get(key) ?? "");
    const next: TestSettings = { ...test(), fields, alpha: String(form.get("alpha") ?? "") };
    commit({ ...s(), test: next });
    try {
      const reply = await probabilityApi.test(next);
      setShown({ test: JSON.stringify(next), reply });
    } catch (reason) {
      fail(reason);
    }
  }

  const invalid = (key: string) => error()?.field === key;
  const describedBy = (key: string) => (invalid(key) ? errorId : undefined);

  return (
    <div class="probability-layout">
      <form class="probability-controls" onSubmit={run} aria-label={t("probability.section.tests")}>
        <div class="probability-field">
          <label for="probability-test">{t("probability.test")}</label>
          <select
            id="probability-test"
            value={test().kind}
            onChange={(e) => save({ kind: e.currentTarget.value as TestKind })}
          >
            <For each={TESTS}>
              {(kind) => (
                <option value={kind} selected={kind === test().kind}>
                  {t(`probability.test.${kind}`)}
                </option>
              )}
            </For>
          </select>
        </div>
        <div class="probability-fields">
          <For each={FIELDS[test().kind]}>
            {(item) => {
              const text = createMemo(() => test().fields[item.key] ?? "");
              return (
                <label class="probability-field" classList={{ wide: item.area }}>
                  <span>{t(item.label)}</span>
                  <Show
                    when={item.area}
                    fallback={
                      <input
                        class="field"
                        type="text"
                        inputmode="decimal"
                        autocomplete="off"
                        name={item.key}
                        value={text()}
                        aria-invalid={invalid(item.key)}
                        aria-describedby={describedBy(item.key)}
                        onChange={(e) => setField(item.key, e.currentTarget.value)}
                      />
                    }
                  >
                    <textarea
                      class="field"
                      rows={item.key === "table" ? 4 : 2}
                      spellcheck={false}
                      name={item.key}
                      placeholder={item.placeholder}
                      value={text()}
                      aria-invalid={invalid(item.key)}
                      aria-describedby={describedBy(item.key)}
                      onChange={(e) => setField(item.key, e.currentTarget.value)}
                    />
                  </Show>
                </label>
              );
            }}
          </For>
        </div>
        <Show when={!chi(test().kind)}>
          <div class="probability-field">
            <label for="probability-alternative">{t("probability.alternative")}</label>
            <select
              id="probability-alternative"
              value={test().alternative}
              onChange={(e) =>
                save({ alternative: e.currentTarget.value as TestSettings["alternative"] })
              }
            >
              <For each={["two", "less", "greater"] as const}>
                {(id) => (
                  <option value={id} selected={id === test().alternative}>
                    {t(`probability.alternative.${id}`)}
                  </option>
                )}
              </For>
            </select>
          </div>
        </Show>
        <label class="probability-field">
          <span>{t("probability.alpha")}</span>
          <input
            class="field"
            type="text"
            inputmode="decimal"
            autocomplete="off"
            name="alpha"
            value={test().alpha}
            aria-invalid={invalid("alpha")}
            aria-describedby={describedBy("alpha")}
            onChange={(e) => save({ alpha: e.currentTarget.value })}
          />
        </label>
        <button type="submit" class="primary">
          {t("probability.run")}
        </button>
        <Show when={error()}>
          {(e) => (
            <p id={errorId} class="error" role="alert">
              {fieldErrorText(e())}
            </p>
          )}
        </Show>
      </form>

      <section
        class="probability-display scroll"
        aria-live="polite"
        aria-label={t("probability.testResult")}
      >
        <Show when={result()} fallback={<p class="hint">{t("probability.testHint")}</p>}>
          {(r) => (
            <div class="probability-test-result">
              <p class="probability-conclusion">
                {t(r().reject ? "probability.reject" : "probability.keep", {
                  p: r().pValueText,
                  alpha: r().alphaText,
                })}
              </p>
              <dl>
                <div>
                  <dt>H₀</dt>
                  <dd>{r().hypotheses?.null ?? t(`probability.null.${test().kind}` as Key)}</dd>
                </div>
                <div>
                  <dt>H₁</dt>
                  <dd>
                    {r().hypotheses?.alternative ?? t(`probability.alt.${test().kind}` as Key)}
                  </dd>
                </div>
                <For each={r().sample}>
                  {(q) => (
                    <div>
                      <dt>{q.symbol}</dt>
                      <dd>{q.text}</dd>
                    </div>
                  )}
                </For>
                <div>
                  <dt>{t("probability.statistic", { symbol: r().symbol })}</dt>
                  <dd data-result="statistic">{r().statisticText}</dd>
                </div>
                <Show when={r().df}>
                  {(df) => (
                    <div>
                      <dt>{t("probability.df")}</dt>
                      <dd data-result="df">{df()}</dd>
                    </div>
                  )}
                </Show>
                <div>
                  <dt>{t("probability.pValue")}</dt>
                  <dd data-result="p">{r().pValueText}</dd>
                </div>
                <Show when={r().interval}>
                  {(ci) => (
                    <div>
                      <dt>
                        {t("probability.confidence", {
                          level: ci().level,
                          parameter: ci().parameter,
                        })}
                      </dt>
                      <dd data-result="interval">{ci().text}</dd>
                    </div>
                  )}
                </Show>
              </dl>
              <For each={r().warnings}>
                {(warning) => <p class="probability-help">{t(`probability.warning.${warning}`)}</p>}
              </For>
              <Show when={r().expected}>
                {(rows) => (
                  <table class="probability-expected">
                    <caption>{t("probability.expected")}</caption>
                    <tbody>
                      <For each={rows()}>
                        {(row) => (
                          <tr>
                            <For each={row}>{(cell) => <td>{cell}</td>}</For>
                          </tr>
                        )}
                      </For>
                    </tbody>
                  </table>
                )}
              </Show>
            </div>
          )}
        </Show>
      </section>
    </div>
  );
}
