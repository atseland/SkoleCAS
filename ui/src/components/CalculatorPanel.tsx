// Kalkulatoren: eksakte svar med brøker og røtter, desimaltall på ett tastetrykk, tidligere svar
// som `ans`. Regningen og historikken ligger i Rust; ingenting lagres i dokumentet.
// Kalkulatoren er frakoblet: den regner bare med det som står i regnestykket (tall, konstanter,
// innebygde funksjoner og tidligere svar) og ser ikke objektene i figuren. Bare vinkelenheten
// følger dokumentet. Historikken regnes ikke ut på nytt når figuren endres.
import { createSignal, For, onMount, Show } from "solid-js";
import { api, type CalcAnswer, type CalcEntry } from "../api";
import { announce, speak } from "../a11y";
import { arrowNav } from "../focus";
import { errorText, language, t, type Key } from "../i18n";
import { insert } from "../keyboard";
import { inDegrees, setDegrees } from "../prefs";
import { fail } from "../state";
import { inform } from "../toast";
import "../styles/calculator.css";
import Formula from "./Formula";
import KeyboardToggle from "./KeyboardToggle";
import { KeyFace } from "./MathKeyboard";
import InputError, { type SourcedFailure } from "./InputError";
import ResultLines, { SIGNS } from "./ResultLines";
import Note from "./Note";

// Motorens historikk slik den vises. Kopien og valget overlever bytte av delapp.
const [history, setHistory] = createSignal<CalcEntry[]>([]);
const [decimal, setDecimal] = createSignal(false);
let fetched = false;

/** Hent det motoren husker fra før panelet først vises. */
function fetchHistory() {
  if (fetched) return;
  fetched = true;
  api.calcHistory().then(setHistory, (reason) => {
    fetched = false;
    fail(reason);
  });
}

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

/** Svaret med ordlyden på valgt språk. */
const worded = (answer: CalcAnswer) =>
  answer.translations.find((other) => other.language === language()) ?? answer;

/** Linjene i formen kalkulatoren viser svar i. */
const lines = (answer: CalcAnswer) => (decimal() ? worded(answer).decimalResult : worded(answer).result);

export default function CalculatorPanel() {
  let field!: HTMLInputElement;
  let log!: HTMLOListElement;
  const [input, setInput] = createSignal("");
  const [error, setError] = createSignal<SourcedFailure>();
  /** Hvor langt tilbake i historikken piltastene har bladd. */
  let back = 0;
  let busy = false;
  onMount(fetchHistory);

  async function run() {
    const source = input();
    if (busy || source.trim() === "") return;
    busy = true;
    try {
      const result = await api.calcRun(source);
      // Er det skrevet videre mens svaret ventet, beholdes det nye.
      if (result.status === "error") {
        if (input() === source) setError({ ...result, source });
      } else {
        setError(undefined);
        setHistory((all) => [...all, { source, answer: result.answer }].slice(-result.kept));
        if (input() === source) setInput("");
        back = 0;
        log.scrollTop = log.scrollHeight;
        const said = lines(result.answer).map(
          async (line) =>
            `${t(SIGNS[line.sign].lead)} ${await speak(line.value.text)}${
              line.condition ? `, ${await speak(line.condition.text)}` : ""
            }`,
        );
        const { note } = result.answer;
        announce([(await Promise.all(said)).join(", "), ...(note ? [errorText(note)] : [])].join(". "));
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

  async function clearHistory() {
    field.focus();
    try {
      await api.calcClear();
    } catch (reason) {
      return fail(reason);
    }
    setHistory([]);
    back = 0;
    inform(() => t("flow.historyCleared"), "info", {
      action: {
        label: () => t("flow.undo"),
        run: () => void api.calcRestore().then(setHistory, fail),
      },
      // Etter en ny utregning er det ikke noe å angre.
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
          {choice("calc.radians", !inDegrees(), () => void setDegrees(false).catch(fail))}
          {choice("calc.degrees", inDegrees(), () => void setDegrees(true).catch(fail))}
        </div>
        <div role="group" aria-label={t("calc.display")}>
          {choice("calc.exact", !decimal(), () => setDecimal(false))}
          {choice("calc.decimal", decimal(), () => setDecimal(true))}
        </div>
        <button
          type="button"
          class="chip"
          disabled={history().length === 0}
          onClick={() => void clearHistory()}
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
                <Formula latex={worded(entry.answer).inputLatex} text={entry.source} />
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
                <output data-exact={worded(entry.answer).exact.text} data-decimal={worded(entry.answer).decimal.text}>
                  <ResultLines lines={lines(entry.answer)} />
                </output>
              </div>
              <Show when={entry.answer.note}>
                {(note) => <Note class="hint calc-note" note={note()} />}
              </Show>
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
      {/* Rett over feltet, som i algebrafeltet. */}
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
        <KeyboardToggle />
        <button type="submit" class="primary">
          {t("calc.run")}
        </button>
      </form>
    </div>
  );
}
