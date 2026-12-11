// Kalkulatoren: eksakte svar med brøker og røtter, desimaltall på ett tastetrykk, tidligere svar
// som `ans`. Regningen og historikken ligger i Rust; ingenting lagres i dokumentet.
// Kalkulatoren er frakoblet: den regner bare med det som står i regnestykket (tall, konstanter,
// innebygde funksjoner og tidligere svar) og ser ikke objektene i figuren. Bare vinkelenheten
// følger dokumentet. Historikken regnes ikke ut på nytt når figuren endres.
import { createEffect, createSignal, For, onSettled, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import { api, type CalcAnswer, type CalcEntry } from "../api";
import { announce, speak } from "../a11y";
import { numberKeys, setNumberKeys } from "../choices";
import { errorText, language, t, type Key } from "../i18n";
import { inDegrees, setDegrees } from "../prefs";
import { fail } from "../state";
import { inform } from "../toast";
import "../styles/calculator.css";
import Formula from "./Formula";
import KeyboardToggle from "./KeyboardToggle";
import InputError, { type SourcedFailure } from "./InputError";
import ResultLines, { SIGNS } from "./ResultLines";
import Note from "./Note";
import { ariaBool } from "../aria";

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

/** En tast: tegnet, teksten som settes inn, og hvor langt markøren flyttes tilbake. */
interface Tast {
  face: JSX.Element;
  /** Navnet skjermleseren leser når tegnet ikke sier det selv. */
  name?: Key;
  text?: string;
  back?: number;
  /** I stedet for å sette inn tekst. */
  run?: () => void;
  look?: "mono" | "tekst" | "tall" | "op";
}

const frac = (top: JSX.Element, bottom: JSX.Element) => (
  <span class="brok">
    <span>{top}</span>
    <span>{bottom}</span>
  </span>
);
const x = () => <i>x</i>;
/** Navnet med −1 løftet, for de inverse trigonometriske tastene. */
const inverse = (name: string) => (
  <>
    {name}
    <sup>−1</sup>
  </>
);

const call = (name: string): Tast => ({ face: name, text: `${name}()`, back: 1 });

/** Svaret med ordlyden på valgt språk. */
const worded = (answer: CalcAnswer) =>
  answer.translations.find((other) => other.language === language()) ?? answer;

/**
 * Linjene i formen kalkulatoren viser svar i. Et eksakt svar som ikke er et desimaltall får
 * desimalverdien under som «≈», også når motoren ikke har lagt den ved selv.
 */
function lines(answer: CalcAnswer) {
  const { result, decimalResult } = worded(answer);
  if (decimal()) return decimalResult;
  const approximate = decimalResult.filter((line) => line.sign === "approx");
  return result.some((line) => line.sign === "approx") ? result : [...result, ...approximate];
}

const COLUMNS = { functions: 10, numbers: 6 };

export default function CalculatorPanel() {
  let field!: HTMLInputElement;
  let log!: HTMLOListElement;
  let toolbar!: HTMLDivElement;
  const [input, setInput] = createSignal("");
  const [error, setError] = createSignal<SourcedFailure>();
  /** Tasten som har tabulatorstoppet i verktøylinjen. */
  const [stop, setStop] = createSignal("f0");
  /** Hvor langt tilbake i historikken piltastene har bladd. */
  let back = 0;
  let busy = false;
  onSettled(fetchHistory);
  /** Et nytt svar rulles fram når det er tegnet; i Solid 2 er listen ikke tegnet rett etter `setHistory`. */
  let follow = false;
  createEffect(
    history,
    () => {
      if (!follow) return;
      follow = false;
      log.scrollTop = log.scrollHeight;
    },
    { defer: true },
  );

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
        follow = true;
        setHistory((all) => [...all, { source, answer: result.answer }].slice(-result.kept));
        if (input() === source) setInput("");
        back = 0;
        const said = lines(result.answer).map(
          async (line) =>
            `${t(SIGNS[line.sign].lead)} ${await speak(line.value.text)}${
              line.condition ? `, ${await speak(line.condition.text)}` : ""
            }`,
        );
        const { note } = result.answer;
        announce(
          [(await Promise.all(said)).join(", "), ...(note ? [errorText(note)] : [])].join(". "),
        );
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
    if (history().length === 0) return;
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

  /** Gjør `edit` i feltet; en tast i verktøylinjen beholder fokuset hvis den ble brukt med tastaturet. */
  function inField(edit: (start: number, end: number) => void) {
    const onKeys = toolbar.contains(document.activeElement) ? document.activeElement : undefined;
    field.focus();
    edit(field.selectionStart ?? field.value.length, field.selectionEnd ?? field.value.length);
    if (onKeys instanceof HTMLElement) onKeys.focus();
  }

  function put(text: string, caret = 0) {
    inField((start, end) => {
      field.setRangeText(text, start, end, "end");
      const at = start + text.length - caret;
      field.setSelectionRange(at, at);
      field.dispatchEvent(new Event("input", { bubbles: true }));
    });
  }

  const move = (step: number) =>
    inField((start) => {
      const at = Math.max(0, Math.min(field.value.length, start + step));
      field.setSelectionRange(at, at);
    });

  const FUNCTIONS: Tast[] = [
    {
      face: (
        <>
          <i>x</i>
          <sup>2</sup>
        </>
      ),
      name: "key.square",
      text: "^2",
    },
    {
      face: (
        <>
          <i>x</i>
          <sup>
            <i>y</i>
          </sup>
        </>
      ),
      name: "key.power",
      text: "^",
    },
    {
      face: (
        <>
          √<i>x</i>
        </>
      ),
      name: "key.sqrt",
      text: "sqrt()",
      back: 1,
    },
    {
      face: (
        <>
          <sup>
            <i>n</i>
          </sup>
          √<i>x</i>
        </>
      ),
      name: "ckey.root",
      text: "^(1/)",
      back: 1,
    },
    {
      face: (
        <>
          |<i>x</i>|
        </>
      ),
      name: "key.abs",
      text: "abs()",
      back: 1,
    },
    { face: frac("1", x()), name: "ckey.inverse", text: "1/()", back: 1 },
    {
      face: (
        <>
          ×10
          <sup>
            <i>n</i>
          </sup>
        </>
      ),
      name: "ckey.times10",
      text: "*10^",
    },
    { face: "%", name: "ckey.percent", text: "%", look: "mono" },
    { face: "°", name: "ckey.degree", text: "°" },
    { face: "π", name: "ckey.pi", text: "π" },
    call("sin"),
    call("cos"),
    call("tan"),
    { face: inverse("sin"), name: "ckey.asin", text: "asin()", back: 1 },
    { face: inverse("cos"), name: "ckey.acos", text: "acos()", back: 1 },
    { face: inverse("tan"), name: "ckey.atan", text: "atan()", back: 1 },
    call("ln"),
    call("log"),
    {
      face: (
        <>
          <i>e</i>
          <sup>
            <i>x</i>
          </sup>
        </>
      ),
      name: "ckey.exp",
      text: "e^()",
      back: 1,
    },
    { face: <i>e</i>, name: "ckey.e", text: "e" },
    {
      face: (
        <>
          <i>n</i>!
        </>
      ),
      name: "calc.factorial",
      text: "!",
    },
    { face: "nCr", name: "ckey.nCr", text: "nCr(, )", back: 3, look: "mono" },
    { face: "nPr", name: "ckey.nPr", text: "nPr(, )", back: 3, look: "mono" },
    { face: "ans", name: "calc.answer", text: "ans", look: "mono" },
    { face: "←", name: "key.left", run: () => move(-1), look: "tekst" },
    { face: "→", name: "key.right", run: () => move(1), look: "tekst" },
    { face: "(", text: "(" },
    { face: ")", text: ")" },
    {
      face: (
        <>
          <svg class="ik ik-s" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v5l3 2" />
          </svg>{" "}
          {t("calc.previous")}
        </>
      ),
      name: "calc.previousName",
      run: () => recall(1),
      look: "tekst",
    },
    {
      face: <>{t("calc.clearField")}</>,
      name: "calc.clearFieldName",
      run: () => {
        replace("");
        back = 0;
        field.focus();
      },
      look: "tekst",
    },
  ];

  const digit = (d: string): Tast => ({ face: d, text: d, look: "tall" });
  const NUMBERS: Tast[] = [
    digit("7"),
    digit("8"),
    digit("9"),
    { face: "÷", name: "ckey.divide", text: "/", look: "op" },
    { face: "·", name: "ckey.times", text: "*", look: "op" },
    { face: "⌫", name: "key.backspace", run: () => erase(), look: "tekst" },
    digit("4"),
    digit("5"),
    digit("6"),
    { face: "−", name: "ckey.minus", text: "-", look: "op" },
    { face: "+", name: "ckey.plus", text: "+", look: "op" },
    { face: "(−)", name: "ckey.negative", text: "-", look: "mono" },
    digit("1"),
    digit("2"),
    digit("3"),
    digit("0"),
    { face: ".", name: "ckey.point", text: ".", look: "tall" },
  ];

  function erase() {
    inField((start, end) => {
      if (start === end && start === 0) return;
      // Hele tegnet, også når det består av to UTF-16-enheter.
      const width = /[\udc00-\udfff]$/.test(field.value.slice(0, start)) ? 2 : 1;
      field.setRangeText("", start === end ? start - width : start, end, "end");
      field.dispatchEvent(new Event("input", { bubbles: true }));
    });
  }

  /** En tast; `id` er plassen i verktøylinjen (`f` funksjoner, `n` tall). */
  const key = (id: string, tast: Tast) => (
    <button
      type="button"
      class={["kalk-tast", { [tast.look ?? ""]: tast.look !== undefined }]}
      data-key={id}
      style={tast.look === "tall" && tast.face === "0" ? { "grid-column": "span 2" } : undefined}
      tabindex={tabStop() === id ? 0 : -1}
      title={tast.name && t(tast.name)}
      onFocus={() => setStop(id)}
      onClick={() => (tast.run ? tast.run() : put(tast.text ?? "", tast.back))}
    >
      {/* Tegnet leses ikke opp; navnet gjør det, slik som på skjermtastaturet. */}
      <span aria-hidden={tast.name ? "true" : undefined}>{tast.face}</span>
      <Show when={tast.name}>{(name) => <span class="visually-hidden">{t(name())}</span>}</Show>
    </button>
  );

  /** Tabulatorstoppet: står det på en talltast som er skjult, går det tilbake til første tast. */
  const tabStop = () => (stop().startsWith("n") && !numberKeys() ? "f0" : stop());

  /** Piltastene flytter mellom tastene: sideveis gjennom alle, opp og ned i gruppen. */
  function navigate(event: KeyboardEvent) {
    const all = [...toolbar.querySelectorAll<HTMLButtonElement>("button")];
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    if (at < 0) return;
    let next = at;
    if (event.key === "ArrowRight") next = (at + 1) % all.length;
    else if (event.key === "ArrowLeft") next = (at - 1 + all.length) % all.length;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = all.length - 1;
    else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      const group = all[at].parentElement;
      if (!group) return;
      const members = [...group.children] as HTMLButtonElement[];
      const columns = group.dataset.group === "numbers" ? COLUMNS.numbers : COLUMNS.functions;
      const to = members.indexOf(all[at]) + (event.key === "ArrowDown" ? columns : -columns);
      if (to >= 0 && to < members.length) next = all.indexOf(members[to]);
    } else return;
    event.preventDefault();
    all[next].focus();
  }

  const choice = (label: Key, pressed: boolean, choose: () => void) => (
    <button type="button" aria-pressed={ariaBool(pressed)} onClick={choose}>
      {t(label)}
    </button>
  );

  return (
    <div class={["panel-body kalk", { "med-tall": numberKeys() }]}>
      <div class="kalk-topp">
        <div class="segment" role="group" aria-label={t("calc.angle")}>
          {choice("calc.radians", !inDegrees(), () => void setDegrees(false).catch(fail))}
          {choice("calc.degrees", inDegrees(), () => void setDegrees(true).catch(fail))}
        </div>
        <div class="segment" role="group" aria-label={t("calc.display")}>
          {choice("calc.exact", !decimal(), () => setDecimal(false))}
          {choice("calc.decimal", decimal(), () => setDecimal(true))}
        </div>
        <span class="fyll" />
        <button
          type="button"
          class="bryter"
          role="switch"
          aria-checked={ariaBool(numberKeys())}
          aria-labelledby="kalk-talltaster"
          onClick={() => setNumberKeys(!numberKeys())}
        >
          <span id="kalk-talltaster" class="bryter-tekst">
            {t("calc.numberKeys")}
          </span>
          <span class="spor">
            <span class="knott" />
          </span>
        </button>
        <button
          type="button"
          class="tekstknapp"
          aria-disabled={ariaBool(history().length === 0)}
          onClick={() => void clearHistory()}
        >
          {t("calc.clear")}
        </button>
      </div>
      <ol ref={log} class="liste kalk-historikk" aria-label={t("calc.history")}>
        <For each={history()}>
          {(entry, index) => (
            <li class="calc-row">
              <button
                type="button"
                class="historikkrad"
                title={t("calc.insert", { name: `ans${index() + 1}` })}
                onClick={() => put(`ans${index() + 1}`)}
              >
                <span class="nr">ans{index() + 1}</span>
                <span class="mat inn">
                  <Formula latex={worded(entry.answer).inputLatex} text={entry.source} />
                </span>
                <output
                  class="svar"
                  data-exact={worded(entry.answer).exact.text}
                  data-decimal={worded(entry.answer).decimal.text}
                >
                  <ResultLines lines={lines(entry.answer)} />
                </output>
              </button>
              <Show when={entry.answer.note}>
                {(note) => <Note class="hint calc-note" note={note()} />}
              </Show>
            </li>
          )}
        </For>
      </ol>
      <div class="kalk-tastatur">
        <div
          ref={toolbar}
          class="kalk-verktoylinje"
          role="toolbar"
          aria-label={t("calc.keys")}
          onKeyDown={navigate}
          onPointerDown={(e) => e.preventDefault()}
          onMouseDown={(e) => e.preventDefault()}
        >
          <div
            class="kalk-funksjoner"
            role="group"
            aria-label={t("calc.functions")}
            data-group="functions"
          >
            <For each={FUNCTIONS}>{(tast) => key(`f${FUNCTIONS.indexOf(tast)}`, tast)}</For>
          </div>
          <Show when={numberKeys()}>
            <div class="kalk-tall" role="group" aria-label={t("calc.numbers")} data-group="numbers">
              <For each={NUMBERS}>{(tast) => key(`n${NUMBERS.indexOf(tast)}`, tast)}</For>
            </div>
          </Show>
        </div>
      </div>
      <div class="komponist kalk-komponist">
        <label class="etikett" for="kalk-inn">
          {t("calc.input")}
        </label>
        {/* Rett over feltet, som i algebrafeltet. */}
        <Show when={error()}>{(e) => <InputError error={e()} id="calc-error" />}</Show>
        <form
          class="inntasting"
          onSubmit={(event) => {
            event.preventDefault();
            void run();
          }}
        >
          <input
            id="kalk-inn"
            ref={field}
            data-complete="calculator"
            role="combobox"
            aria-autocomplete="list"
            aria-expanded="false"
            aria-controls="completions"
            data-math
            type="text"
            value={input()}
            onInput={(e) => typed(e.currentTarget.value)}
            onKeyDown={keys}
            aria-invalid={ariaBool(error() !== undefined)}
            aria-describedby={error() ? "calc-error" : undefined}
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
          />
          <KeyboardToggle />
          <button
            type="submit"
            class="sendknapp"
            aria-label={t("calc.runKey")}
            title={t("calc.runKey")}
          >
            <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M12 19V5M5.5 11.5 12 5l6.5 6.5" />
            </svg>
          </button>
        </form>
      </div>
    </div>
  );
}
