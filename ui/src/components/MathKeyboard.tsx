// Eget skjermtastatur. Tastene tar ikke fokus fra feltet når de klikkes.
import { createSignal, For, Show } from "solid-js";
import { arrowNav } from "../focus";
import { t, type Key } from "../i18n";
import { backspace, closeKeyboard, insert, moveCaret, submit } from "../keyboard";
import Icon from "./Icon";
import { ariaBool } from "../aria";

interface KeyDef {
  label: string;
  /** Teksten som settes inn; standard er etiketten. */
  text?: string;
  /** Hvor mange tegn markøren flyttes tilbake. */
  back?: number;
  name?: Key;
  run?: () => void;
  wide?: boolean;
}

const plain = (...labels: string[]): KeyDef[] => labels.map((label) => ({ label }));
const call = (name: string, args = ""): KeyDef => ({
  label: name,
  text: `${name}(${args})`,
  back: args.length + 1,
});

const LEFT: KeyDef = { label: "←", name: "key.left", run: () => moveCaret(-1) };
const RIGHT: KeyDef = { label: "→", name: "key.right", run: () => moveCaret(1) };
const BACK: KeyDef = { label: "⌫", name: "key.backspace", run: backspace };
const ENTER: KeyDef = { label: "⏎", name: "key.enter", run: submit };
const EDITING = [LEFT, RIGHT, BACK, ENTER];

const NUMBERS: KeyDef[][] = [
  [
    ...plain("x", "y"),
    { label: "a²", text: "^2", name: "key.square" },
    { label: "aᵇ", text: "^", name: "key.power" },
    ...plain("7", "8", "9"),
    { label: "÷", text: "/" },
  ],
  [
    { label: "√", text: "sqrt()", back: 1, name: "key.sqrt" },
    { label: "|a|", text: "||", back: 1, name: "key.abs" },
    ...plain("(", ")", "4", "5", "6"),
    { label: "·", text: "*" },
  ],
  [...plain("π", "e", "<", ">", "1", "2", "3"), { label: "−", text: "-" }],
  [...plain("=", ",", ":=", "_", "0", ".", "°"), { label: "+" }],
  EDITING,
];

const FUNCTIONS: KeyDef[][] = [
  ["sin", "cos", "tan", "asin", "acos", "atan"].map((n) => call(n)),
  [call("ln"), call("lg"), call("log", ", "), call("exp"), call("sqrt"), call("cbrt")],
  [call("abs"), call("floor"), call("ceil"), call("round"), call("min", ", "), call("max", ", ")],
  [call("nCr", ", "), call("nPr", ", "), call("root", ", "), ...plain("!", "%", ",")],
  EDITING,
];

const letters = (upper: boolean): KeyDef[][] => {
  // oxlint-disable-next-line typescript/no-misused-spread -- én tast per bokstav; tekstene i i18n har bare enkle bokstaver
  const row = (chars: string) => plain(...(upper ? chars.toUpperCase() : chars));
  return [
    // De to øverste radene har bokstavene språket skriver.
    row(t("keyboard.lettersTop")),
    row(t("keyboard.lettersMiddle")),
    [...row("zxcvbnm"), ...plain("(", ")", "'", '"')],
  ];
};

const GREEK: KeyDef[][] = [
  plain("α", "β", "γ", "δ", "ε", "θ", "λ", "μ"),
  plain("ρ", "σ", "τ", "φ", "ψ", "ω", "Γ", "Δ"),
  plain("Θ", "Λ", "Σ", "Φ", "Ψ", "Ω", "∞", "π"),
  plain("≤", "≥", "≠", "∧", "∨", "¬", "{", "}"),
  EDITING,
];

const TABS = ["123", "f(x)", "ABC", "αβγ"] as const;

/** Tegnet på en tast, med et navn skjermleseren leser i stedet når tasten har et. */
export function KeyFace(props: { label: string; name?: Key }) {
  return (
    <Show when={props.name} fallback={props.label}>
      {(name) => (
        <>
          <span aria-hidden="true">{props.label}</span>
          <span class="visually-hidden">{t(name())}</span>
        </>
      )}
    </Show>
  );
}

export default function MathKeyboard(props: { docked?: boolean }) {
  const [tab, setTab] = createSignal<(typeof TABS)[number]>("123");
  const [upper, setUpper] = createSignal(false);
  const rows = () => {
    switch (tab()) {
      case "123":
        return NUMBERS;
      case "f(x)":
        return FUNCTIONS;
      case "αβγ":
        return GREEK;
      case "ABC":
        return [
          ...letters(upper()),
          [
            { label: "⇧", name: "key.shift" as const, run: () => setUpper(!upper()) },
            { label: "␣", text: " ", name: "key.space" as const, wide: true },
            ...EDITING,
          ],
        ];
    }
  };

  const press = (key: KeyDef) => (key.run ? key.run() : insert(key.text ?? key.label, key.back));

  return (
    <section
      class={["keyboard", { dokket: props.docked }]}
      data-keyboard
      aria-label={t("keyboard.label")}
      // Beholder fokus og markør i feltet.
      onPointerDown={(e) => e.preventDefault()}
      onMouseDown={(e) => e.preventDefault()}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          closeKeyboard();
        }
      }}
    >
      <div class="keyboard-bar">
        <div role="tablist" aria-label={t("keyboard.tabs")} onKeyDown={arrowNav}>
          <For each={TABS}>
            {(name) => (
              <button
                type="button"
                role="tab"
                aria-selected={ariaBool(tab() === name)}
                tabindex={tab() === name ? 0 : -1}
                onClick={() => setTab(name)}
                onFocus={() => setTab(name)}
              >
                {name}
              </button>
            )}
          </For>
        </div>
        <button
          type="button"
          class="icon-button"
          aria-label={t("keyboard.close")}
          title={t("keyboard.close")}
          onClick={closeKeyboard}
        >
          <Icon name="close" />
        </button>
      </div>
      <div class="keys" role="tabpanel" aria-label={tab()} onKeyDown={arrowNav}>
        <For each={rows()}>
          {(row) => (
            <div class="key-row">
              <For each={row}>
                {(key) => (
                  <button
                    type="button"
                    class={["key", { wide: key.wide, action: key.run !== undefined }]}
                    title={key.name && t(key.name)}
                    aria-pressed={ariaBool(key.name === "key.shift" ? upper() : undefined)}
                    onClick={() => press(key)}
                  >
                    <KeyFace label={key.label} name={key.name} />
                  </button>
                )}
              </For>
            </div>
          )}
        </For>
      </div>
    </section>
  );
}
