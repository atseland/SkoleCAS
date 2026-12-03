// Hvilket felt skjermtastaturet skriver i, og om det vises.
import { createSignal } from "solid-js";

export const [keyboardOpen, setKeyboardOpen] = createSignal(false);
let target: HTMLInputElement | undefined;
/** Satt når brukeren lukker tastaturet; da åpnes det ikke av seg selv igjen. */
let dismissed = false;

const mathInput = (node: EventTarget | null) =>
  node instanceof HTMLInputElement && node.hasAttribute("data-math") ? node : undefined;

export function watchFocus() {
  // Tastaturet lukkes ikke når fokus flytter seg: da ville innholdet hoppe under pekeren midt i
  // et klikk, og klikket gå tapt.
  const focused = (event: FocusEvent) => {
    const input = mathInput(event.target);
    if (!input) return;
    target = input;
    if (!dismissed) setKeyboardOpen(true);
  };
  document.addEventListener("focusin", focused);
  return () => document.removeEventListener("focusin", focused);
}

export function closeKeyboard() {
  dismissed = true;
  setKeyboardOpen(false);
  if (target?.isConnected) target.focus();
}

/** Skjul uten å huske det, f.eks. når feltene byttes ut. */
export const hideKeyboard = () => setKeyboardOpen(false);

export function toggleKeyboard() {
  if (keyboardOpen()) return closeKeyboard();
  dismissed = false;
  setKeyboardOpen(true);
  if (target?.isConnected) target.focus();
}

function withTarget(edit: (input: HTMLInputElement, start: number, end: number) => void) {
  const input = target;
  if (!input?.isConnected) return;
  const focusWasOnKeys = document.activeElement;
  input.focus();
  edit(input, input.selectionStart ?? input.value.length, input.selectionEnd ?? input.value.length);
  // Tastaturbrukere blir stående på tasten de trykket.
  if (focusWasOnKeys instanceof HTMLElement && focusWasOnKeys.closest("[data-keyboard]")) {
    focusWasOnKeys.focus();
  }
}

const changed = (input: HTMLInputElement) =>
  input.dispatchEvent(new Event("input", { bubbles: true }));

/** Sett inn tekst ved markøren; `back` flytter markøren tilbake, f.eks. inn i en parentes. */
export function insert(text: string, back = 0) {
  withTarget((input, start, end) => {
    input.setRangeText(text, start, end, "end");
    const caret = start + text.length - back;
    input.setSelectionRange(caret, caret);
    changed(input);
  });
}

export function backspace() {
  withTarget((input, start, end) => {
    if (start === end && start === 0) return;
    // Hele tegnet, også når det består av to UTF-16-enheter.
    const width = /[\udc00-\udfff]$/.test(input.value.slice(0, start)) ? 2 : 1;
    input.setRangeText("", start === end ? start - width : start, end, "end");
    changed(input);
  });
}

export function moveCaret(step: number) {
  withTarget((input, start) => {
    const caret = Math.max(0, Math.min(input.value.length, start + step));
    input.setSelectionRange(caret, caret);
  });
}

export function submit() {
  if (target?.isConnected) target.form?.requestSubmit();
}
