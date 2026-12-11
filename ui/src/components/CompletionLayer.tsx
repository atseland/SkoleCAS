// Autoforslag og parameterhint for alle felt merket `data-complete`. Én lytter for hele appen, så
// panelene bare trenger merket. Forslagene kommer fra motoren; her vises de og velges de.
//
// Tastene lyttes på selve feltet, så de tas før panelets egne (Enter, piltaster og Escape).
import { createEffect, createSignal, For, onSettled, Show } from "solid-js";
import { fieldInput, fieldOf, openHelp, recent, remember, touched, write, writing } from "../help";
import { helpApi, type Completion, type SignatureHint, type Suggestion } from "../helpApi";
import { language, t } from "../i18n";
import { fail } from "../state";
import "../styles/help.css";
import { track } from "../transport";
import { newest } from "../queue";
import { ariaBool } from "../aria";

/** Så lenge det skrives uten opphold hentes ingenting; Enter rett etter siste tegn sender inn. */
const PAUSE_MS = 90;
/** Plassen listen helst vil ha under feltet. */
const ROOM = 280;
const WIDTH = 420;

/** `type`: det skrives. `ask`: brukeren ber om listen. `hint`: bare markøren flyttet seg. */
type Reason = "type" | "ask" | "hint";

interface Popup {
  input: HTMLInputElement;
  value: string;
  caret: number;
  completion: Completion;
}

interface Shown {
  input: HTMLInputElement;
  hint: SignatureHint;
}

interface Place {
  left: number;
  top?: number;
  bottom?: number;
  height: number;
}

const [popup, setPopup] = createSignal<Popup>();
const [hint, setHint] = createSignal<Shown>();
const [active, setActive] = createSignal(0);
const [announcement, setAnnouncement] = createSignal("");
/** Øker når noe ruller, så listen følger feltet. */
const [scrolled, setScrolled] = createSignal(0);

/** Plassholderne som er satt inn i et felt og som Tab hopper mellom. */
const pending = new WeakMap<HTMLInputElement, Set<string>>();

let timer: number | undefined;
/** Hver ny forespørsel, og alt som lukker lista, gjør svaret underveis foreldet. */
const ask = newest();
// Den utsatte hentingen regnes som underveis.
let delayed: (() => void) | undefined;

function forget() {
  window.clearTimeout(timer);
  delayed?.();
  ask();
}

function close() {
  forget();
  setPopup(undefined);
  setHint(undefined);
  setAnnouncement("");
}

function schedule(input: HTMLInputElement, reason: Reason) {
  forget();
  const done = (delayed = track());
  timer = window.setTimeout(
    () => {
      void request(input, reason);
      done();
    },
    reason === "ask" ? 0 : PAUSE_MS,
  );
}

async function request(input: HTMLInputElement, reason: Reason) {
  const current = ask();
  const value = input.value;
  const caret = input.selectionStart ?? value.length;
  try {
    const completion = await helpApi.complete(value, caret, {
      field: fieldOf(input),
      language: language(),
      recent: recent(),
      force: reason === "ask",
    });
    // Svaret gjelder bare teksten det ble spurt om.
    if (!current() || document.activeElement !== input || input.value !== value) return;
    const listed = reason !== "hint" && completion.suggestions.length > 0;
    setActive(0);
    setPopup(listed ? { input, value, caret, completion } : undefined);
    setHint(completion.signature ? { input, hint: completion.signature } : undefined);
    if (listed) setAnnouncement(t("complete.count", { n: completion.suggestions.length }));
    else setAnnouncement(reason === "ask" ? t("complete.none") : "");
  } catch (reason) {
    fail(reason);
  }
}

function accept(shown: Popup, suggestion: Suggestion) {
  const { input, completion } = shown;
  // Et klikk på en liste teksten har gått fra, skal ikke erstatte noe annet.
  if (input.value !== shown.value) return;
  const from = completion.from;
  close();
  input.focus();
  write(input, suggestion.insert, from, completion.to);
  const first = suggestion.placeholders.at(0);
  if (first) {
    const tokens = pending.get(input) ?? new Set<string>();
    for (const [a, b] of suggestion.placeholders) tokens.add(suggestion.insert.slice(a, b));
    pending.set(input, tokens);
    input.setSelectionRange(from + first[0], from + first[1]);
  } else {
    input.setSelectionRange(from + suggestion.caret, from + suggestion.caret);
  }
  remember(suggestion.id);
  schedule(input, "hint");
}

/** Merk neste (eller forrige) uutfylte plassholder. Uten flere går Tab videre som vanlig. */
function jump(input: HTMLInputElement, back: boolean): boolean {
  const found: [number, number][] = [];
  for (const token of pending.get(input) ?? []) {
    for (let at = input.value.indexOf(token); at >= 0; at = input.value.indexOf(token, at + 1)) {
      found.push([at, at + token.length]);
    }
  }
  found.sort((a, b) => a[0] - b[0]);
  const start = input.selectionStart ?? 0;
  const end = input.selectionEnd ?? start;
  const next = back ? found.filter((p) => p[1] <= start).at(-1) : found.find((p) => p[0] >= end);
  if (!next) return false;
  input.setSelectionRange(next[0], next[1]);
  setPopup(undefined);
  schedule(input, "hint");
  return true;
}

function keys(event: KeyboardEvent) {
  if (event.isComposing) return;
  const input = event.currentTarget as HTMLInputElement;
  const command = event.ctrlKey || event.metaKey;
  const plain = !command && !event.altKey;
  const consume = () => {
    event.preventDefault();
    event.stopPropagation();
  };
  // Med Skift er det raden som merkes (CAS-raden, `casRowKeys`), ikke forslagslista.
  if (command && !event.shiftKey && event.code === "Space") {
    consume();
    return schedule(input, "ask");
  }
  if (event.key === "F1") {
    consume();
    close();
    return void openHelp(input);
  }
  const shown = popup();
  // En liste som ikke gjelder teksten slik den står nå, tar ingen taster.
  const current =
    shown && shown.value === input.value && shown.caret === input.selectionStart
      ? shown
      : undefined;
  if (current && plain) {
    const list = current.completion.suggestions;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      consume();
      return void setActive(
        (i) => (i + (event.key === "ArrowDown" ? 1 : -1) + list.length) % list.length,
      );
    }
    if ((event.key === "Enter" || event.key === "Tab") && !event.shiftKey) {
      consume();
      return accept(current, list[active()]);
    }
  }
  if (event.key === "Escape" && (popup() || hint())) {
    consume();
    return close();
  }
  if (event.key === "Tab" && plain && jump(input, event.shiftKey)) return consume();
  if (event.key === "Enter") close();
}

const typed = (event: Event) => {
  if (!writing) schedule(event.currentTarget as HTMLInputElement, "type");
};

const moved = (event: Event) => {
  if (
    event instanceof KeyboardEvent &&
    !["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)
  ) {
    return;
  }
  setPopup(undefined);
  schedule(event.currentTarget as HTMLInputElement, "hint");
};

function detach(event: Event) {
  const input = event.currentTarget as HTMLInputElement;
  input.removeEventListener("keydown", keys);
  input.removeEventListener("input", typed);
  input.removeEventListener("keyup", moved);
  input.removeEventListener("click", moved);
  input.removeEventListener("blur", detach);
  close();
}

function attach(node: unknown) {
  const input = fieldInput(node);
  if (!input) return;
  touched(input);
  input.addEventListener("keydown", keys);
  input.addEventListener("input", typed);
  input.addEventListener("keyup", moved);
  input.addEventListener("click", moved);
  input.addEventListener("blur", detach);
}

const canvas = document.createElement("canvas").getContext("2d");

/** Under markøren når det er plass, ellers over feltet. Et hint alene legges helst over. */
function place(input: HTMLInputElement, from: number, listed: boolean): Place {
  const box = input.getBoundingClientRect();
  const style = getComputedStyle(input);
  let offset = 0;
  if (canvas) {
    canvas.font = `${style.fontStyle} ${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
    offset = canvas.measureText(input.value.slice(0, from)).width;
  }
  const edge = parseFloat(style.borderLeftWidth) + parseFloat(style.paddingLeft);
  const wanted = box.left + Math.min(Math.max(0, edge + offset - input.scrollLeft), box.width);
  const left = Math.max(8, Math.min(wanted, window.innerWidth - WIDTH - 8));
  const below = window.innerHeight - box.bottom - 12;
  const above = box.top - 12;
  const under = listed ? below >= ROOM || below >= above : above < 90;
  return under
    ? { left, top: box.bottom + 4, height: below }
    : { left, bottom: window.innerHeight - box.top + 4, height: above };
}

function Signature(props: { hint: SignatureHint }) {
  const parts = () => {
    const [from, to] = props.hint.params[props.hint.active] ?? [0, 0];
    const label = props.hint.label;
    return [label.slice(0, from), label.slice(from, to), label.slice(to)];
  };
  return (
    <div class="completion-hint" id="completion-hint" role="tooltip">
      <code>
        {parts()[0]}
        <strong data-active-param>{parts()[1]}</strong>
        {parts()[2]}
      </code>
      <Show when={props.hint.others > 0}>
        <span class="completion-others">{t("complete.others", { n: props.hint.others })}</span>
      </Show>
    </div>
  );
}

export default function CompletionLayer() {
  let list!: HTMLUListElement;

  onSettled(() => {
    const focused = (event: FocusEvent) => attach(event.target);
    const helpKey = (event: KeyboardEvent) => {
      if (event.key !== "F1" || event.defaultPrevented) return;
      event.preventDefault();
      if (!(event.target instanceof Element && event.target.closest("dialog"))) void openHelp();
    };
    document.addEventListener("focusin", focused);
    window.addEventListener("keydown", helpKey);
    window.addEventListener("resize", close);
    // Skjermtastaturet sender inn uten at feltet får en tast.
    document.addEventListener("submit", close, true);
    const follow = () => setScrolled((n) => n + 1);
    document.addEventListener("scroll", follow, true);
    attach(document.activeElement);
    return () => {
      document.removeEventListener("focusin", focused);
      window.removeEventListener("keydown", helpKey);
      window.removeEventListener("resize", close);
      document.removeEventListener("submit", close, true);
      document.removeEventListener("scroll", follow, true);
      close();
    };
  });

  // Feltet forteller skjermleseren om listen er framme og hvilket forslag som er valgt.
  let expanded: HTMLInputElement | undefined;
  createEffect(
    () => {
      const shown = popup();
      return shown && { input: shown.input, at: active() };
    },
    (shown) => {
      const before = expanded;
      expanded = shown?.input;
      if (before && before !== shown?.input) {
        before.setAttribute("aria-expanded", "false");
        before.removeAttribute("aria-activedescendant");
      }
      if (!shown) return;
      shown.input.setAttribute("aria-expanded", "true");
      shown.input.setAttribute("aria-activedescendant", `completion-${shown.at}`);
    },
  );

  let described: HTMLInputElement | undefined;
  createEffect(
    () => hint()?.input,
    (input) => {
      const before = described;
      described = input;
      const describe = (field: HTMLInputElement, on: boolean) => {
        const others = (field.getAttribute("aria-describedby") ?? "")
          .split(" ")
          .filter((id) => id && id !== "completion-hint");
        const ids = on ? [...others, "completion-hint"] : others;
        if (ids.length) field.setAttribute("aria-describedby", ids.join(" "));
        else field.removeAttribute("aria-describedby");
      };
      if (before && before !== input) describe(before, false);
      if (input) describe(input, true);
    },
  );

  createEffect(
    () => (popup() ? active() : undefined),
    (at) => {
      if (at !== undefined) list.children[at]?.scrollIntoView({ block: "nearest" });
    },
  );

  const position = () => {
    scrolled();
    const shown = popup();
    const input = shown?.input ?? hint()?.input;
    if (!input) return undefined;
    return place(input, shown?.completion.from ?? input.selectionStart ?? 0, shown !== undefined);
  };
  const css = () => {
    const at = position();
    if (!at) return { display: "none" };
    return {
      left: `${at.left}px`,
      top: at.top === undefined ? "auto" : `${at.top}px`,
      bottom: at.bottom === undefined ? "auto" : `${at.bottom}px`,
      "max-height": `${Math.max(80, at.height)}px`,
    };
  };

  return (
    <>
      <div
        class="completion"
        // Et landemerke mens forslagene eller hjelpen er framme.
        role="region"
        aria-label={t("a11y.completion")}
        style={css()}
        // Markøren blir stående i feltet.
        onPointerDown={(e) => e.preventDefault()}
        onMouseDown={(e) => e.preventDefault()}
      >
        <Show when={hint()}>{(shown) => <Signature hint={shown().hint} />}</Show>
        <ul
          ref={list}
          id="completions"
          class="completion-list"
          role="listbox"
          aria-label={t("complete.list")}
          hidden={!popup()}
        >
          <For each={popup()?.completion.suggestions ?? []}>
            {(suggestion, index) => (
              <li
                id={`completion-${index()}`}
                role="option"
                aria-selected={ariaBool(active() === index())}
                onPointerMove={() => setActive(index())}
                onClick={() => {
                  const open = popup();
                  if (open) accept(open, suggestion);
                }}
              >
                <span class="completion-label">
                  <code>{suggestion.label}</code>
                  <span class="completion-kind">
                    {suggestion.objectKind
                      ? t(`complete.object.${suggestion.objectKind}`)
                      : t(`complete.kind.${suggestion.kind}`)}
                  </span>
                </span>
                <Show when={active() === index() && suggestion.description}>
                  <span class="completion-description">{suggestion.description}</span>
                </Show>
              </li>
            )}
          </For>
        </ul>
        <Show when={popup()}>
          <p class="completion-keys" aria-hidden="true">
            {t("complete.keys")}
          </p>
        </Show>
      </div>
      <div class="visually-hidden" aria-live="polite" data-completion-status>
        {announcement()}
      </div>
    </>
  );
}
