// Hvilket felt skjermtastaturet skriver i, og om det vises.
import { createSignal } from "solid-js";
import { store, stored } from "./storage";

export const [keyboardOpen, setKeyboardOpen] = createSignal(false);
let target: HTMLInputElement | undefined;

// --- layout-ux ---
/** Brukerens valg: `auto` til tastaturet selv er åpnet eller lukket. Huskes mellom økter. */
type Choice = "auto" | "open" | "closed";
const CHOICES: Choice[] = ["auto", "open", "closed"];
let choice = stored("keyboard", (v) => (CHOICES as string[]).includes(v), "auto") as Choice;

function choose(next: Choice) {
  choice = next;
  store("keyboard", next);
}

const mathInput = (node: EventTarget | null) =>
  node instanceof HTMLInputElement && node.hasAttribute("data-math") ? node : undefined;

export function watchFocus() {
  // Nettleseren kan ikke si om det finnes et fysisk tastatur. Uten et eget valg åpnes
  // skjermtastaturet derfor bare når feltet berøres med finger eller penn.
  let touched = false;
  const pressed = (event: PointerEvent) => (touched = event.pointerType !== "mouse");
  const typed = () => (touched = false);
  // Tastaturet lukkes ikke når fokus flytter seg: da ville innholdet hoppe under pekeren midt i
  // et klikk, og klikket gå tapt.
  const focused = (event: FocusEvent) => {
    const input = mathInput(event.target);
    if (!input) return;
    target = input;
    if (choice === "open" || (choice === "auto" && touched)) setKeyboardOpen(true);
  };
  // Et felt som alt har fokus, får ikke et nytt `focusin` når det berøres.
  const tapped = (event: MouseEvent) => {
    if (touched && choice !== "closed" && mathInput(event.target)) setKeyboardOpen(true);
  };
  document.addEventListener("pointerdown", pressed, true);
  document.addEventListener("keydown", typed, true);
  document.addEventListener("focusin", focused);
  document.addEventListener("click", tapped);
  return () => {
    document.removeEventListener("pointerdown", pressed, true);
    document.removeEventListener("keydown", typed, true);
    document.removeEventListener("focusin", focused);
    document.removeEventListener("click", tapped);
  };
}

export function closeKeyboard() {
  choose("closed");
  setKeyboardOpen(false);
  if (target?.isConnected) target.focus();
}

/** Skjul uten å huske det, f.eks. når feltene byttes ut. */
export const hideKeyboard = () => setKeyboardOpen(false);

export function toggleKeyboard() {
  if (keyboardOpen()) return closeKeyboard();
  choose("open");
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
