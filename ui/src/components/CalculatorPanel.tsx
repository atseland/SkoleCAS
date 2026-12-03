// Kalkulatoren: eksakte svar med brøker og røtter, desimaltall på ett tastetrykk, tidligere svar
// som `ans`. Regningen skjer i Rust; ingenting lagres i dokumentet.
import { createSignal, For, Show } from "solid-js";
import { api, type CalcAnswer } from "../api";
import { announce, speak } from "../a11y";
import { arrowNav } from "../focus";
import { t, type Key } from "../i18n";
import { insert } from "../keyboard";
import { fail } from "../state";
import { inform } from "../toast";
import { store, stored } from "../storage";
import "../styles/calculator.css";
import Formula from "./Formula";
import { KeyFace } from "./MathKeyboard";
import InputError, { type SourcedFailure } from "./InputError";

interface Entry {
  source: string;
  answer: CalcAnswer;
}

/** Flest svar som huskes; motoren tar imot like mange. */
const KEPT = 100;

// Historikken og valgene overlever bytte av delapp.
const [history, setHistory] = createSignal<Entry[]>([]);
const [degrees, setDegreesSignal] = createSignal(
  stored("calc.angle", (v) => v === "deg" || v === "rad", "rad") === "deg",
);
const [decimal, setDecimal] = createSignal(false);

function setDegrees(on: boolean) {
  setDegreesSignal(on);
  store("calc.angle", on ? "deg" : "rad");
}

// --- settings/export/exam ---
/** Kalkulatoren følger dokumentet når det velger en vinkelenhet; valget kan endres her etterpå. */
export const setCalculatorAngle = setDegrees;
// --- /settings/export/exam ---

/** Hurtigtaster: etikett, teksten som settes inn og hvor langt markøren flyttes tilbake. */
const KEYS: [string, string, number, Key?][] = [
  ["√", "sqrt()", 1, "key.sqrt"],
  ["xʸ", "^", 0, "key.power"],
  ["π", "π", 0],
  ["(", "(", 0],
  [")", ")", 0],
  ["n!", "!", 0, "calc.factorial"],
  ["nCr", "nCr(, )", 3],
  ["nPr", "nPr(, )", 3],
  ["ans", "ans", 0, "calc.answer"],
];

export default function CalculatorPanel() {
  let field!: HTMLInputElement;
  let log!: HTMLOListElement;
  const [input, setInput] = createSignal("");
  const [error, setError] = createSignal<SourcedFailure>();
  /** Hvor langt tilbake i historikken piltastene har bladd. */
  let back = 0;
  let busy = false;

  async function run() {
    const source = input();
    if (busy || source.trim() === "") return;
    busy = true;
    try {
      const answers = history().map((e) => e.answer.exact.text);
      const result = await api.calculate(source, degrees(), answers);
      // --- flyt --- Er det skrevet videre mens svaret ventet, beholdes det nye.
      if (result.status === "error") {
        if (input() === source) setError({ ...result, source });
      } else {
        setError(undefined);
        setHistory((all) => [...all, { source, answer: result.answer }].slice(-KEPT));
        if (input() === source) setInput("");
        back = 0;
        log.scrollTop = log.scrollHeight;
        // --- a11y ---
        const shown = decimal() ? result.answer.decimal : result.answer.exact;
        announce(`${t(decimal() ? "a11y.approx" : "a11y.equals")} ${await speak(shown.text)}`);
      }
    } catch (reason) {
      fail(reason);
    } finally {
      busy = false;
    }
  }

  function recall(step: number) {
    const all = history();
    back = Math.max(0, Math.min(all.length, back + step));
    replace(back === 0 ? "" : all[all.length - back].source);
  }

  function keys(event: KeyboardEvent) {
    if (event.isComposing) return;
    if (event.key === "ArrowUp") recall(1);
    else if (event.key === "ArrowDown") recall(-1);
    else if (event.key === "Escape" && input() !== "") {
      setInput("");
      setError(undefined);
      back = 0;
    } else if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      setDecimal(!decimal());
      void run();
    } else return;
    event.preventDefault();
  }

  function typed(value: string) {
    // En regneoperasjon først fortsetter fra forrige svar.
    setInput(history().length > 0 && /^[+*/^·×÷]$/.test(value) ? `ans${value}` : value);
    setError(undefined);
  }

  /** Legg `source` i feltet; en feil gjaldt det som stod der før. */
  function replace(source: string) {
    setInput(source);
    setError(undefined);
  }

  // --- flyt ---
  function clearHistory() {
    const kept = history();
    setHistory([]);
    back = 0;
    field.focus();
    inform(t("flow.historyCleared"), "info", {
      action: { label: t("flow.undo"), run: () => setHistory(kept) },
      // Etter en ny utregning ville den gamle historikken skrevet over den.
      valid: () => history().length === 0,
    });
  }

  function put(text: string, caret = 0) {
    field.focus();
    insert(text, caret);
  }

  const choice = (label: Key, pressed: boolean, choose: () => void) => (
    <button type="button" class="chip" aria-pressed={pressed} onClick={choose}>
      {t(label)}
    </button>
  );

  return (
    <div class="panel-body calculator">
      <div class="calc-options">
        <div role="group" aria-label={t("calc.angle")}>
          {choice("calc.radians", !degrees(), () => setDegrees(false))}
          {choice("calc.degrees", degrees(), () => setDegrees(true))}
        </div>
        <div role="group" aria-label={t("calc.display")}>
          {choice("calc.exact", !decimal(), () => setDecimal(false))}
          {choice("calc.decimal", decimal(), () => setDecimal(true))}
        </div>
        <button
          type="button"
          class="chip"
          disabled={history().length === 0}
          onClick={clearHistory}
        >
          {t("calc.clear")}
        </button>
      </div>
      <ol ref={log} class="cas-rows" aria-label={t("calc.history")}>
        <For each={history()}>
          {(entry, index) => (
            <li class="calc-row">
              <button
                type="button"
                class="definition"
                title={t("calc.recall")}
                onClick={() => {
                  replace(entry.source);
                  field.focus();
                }}
              >
                <Formula latex={entry.answer.inputLatex} text={entry.source} />
                <span class="visually-hidden">. {t("calc.recall")}</span>
              </button>
              <div class="calc-answer">
                <button
                  type="button"
                  class="cas-number"
                  title={t("calc.insert", { name: `ans${index() + 1}` })}
                  aria-label={t("calc.insert", { name: `ans${index() + 1}` })}
                  onClick={() => put(`ans${index() + 1}`)}
                >
                  ans{index() + 1}
                </button>
                <output data-exact={entry.answer.exact.text} data-decimal={entry.answer.decimal.text}>
                  <Formula
                    latex={
                      decimal()
                        ? `\\approx ${entry.answer.decimal.latex}`
                        : `= ${entry.answer.exact.latex}`
                    }
                    text={decimal() ? entry.answer.decimal.text : entry.answer.exact.text}
                    lead={decimal() ? "a11y.approx" : "a11y.equals"}
                  />
                </output>
              </div>
            </li>
          )}
        </For>
      </ol>
      <div
        class="modes calc-keys"
        role="toolbar"
        aria-label={t("calc.keys")}
        onKeyDown={arrowNav}
        onPointerDown={(e) => e.preventDefault()}
        onMouseDown={(e) => e.preventDefault()}
      >
        <For each={KEYS}>
          {([label, text, caret, name]) => (
            <button
              type="button"
              class="chip"
              title={name && t(name)}
              onClick={() => put(text, caret)}
            >
              <KeyFace label={label} name={name} />
            </button>
          )}
        </For>
      </div>
      {/* --- flyt --- Rett over feltet, som i algebrafeltet. */}
      <Show when={error()}>{(e) => <InputError error={e()} id="calc-error" />}</Show>
      <form
        class="input-row"
        onSubmit={(event) => {
          event.preventDefault();
          void run();
        }}
      >
        <input
          ref={field}
          // --- help ---
          data-complete="calculator"
          role="combobox"
          aria-autocomplete="list"
          aria-expanded="false"
          aria-controls="completions"
          data-math
          type="text"
          class="field"
          value={input()}
          onInput={(e) => typed(e.currentTarget.value)}
          onKeyDown={keys}
          aria-label={t("calc.input")}
          aria-invalid={error() !== undefined}
          aria-describedby={error() ? "calc-error" : undefined}
          autocomplete="off"
          autocapitalize="off"
          spellcheck={false}
        />
        <button type="submit" class="primary">
          {t("calc.run")}
        </button>
      </form>
    </div>
  );
}
