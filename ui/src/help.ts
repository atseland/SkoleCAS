// --- help ---
// Delt tilstand for autoforslag og kommandohjelp: hvilke felt som har forslag, hva brukeren nylig
// har valgt, og om hjelpen er framme.
import { createSignal } from "solid-js";
import { helpApi, type Field } from "./helpApi";
import { panels, togglePanel } from "./layout";
import { fail } from "./state";
import { store, stored } from "./storage";

/** Feltene med autoforslag er merket `data-complete="<felt>"`. */
export const fieldInput = (node: unknown): HTMLInputElement | undefined =>
  node instanceof HTMLInputElement && node.dataset.complete && !node.closest("dialog")
    ? node
    : undefined;

export const fieldOf = (input: HTMLInputElement) => input.dataset.complete as Field;

const MOST_RECENT = 10;

export function recent(): string[] {
  try {
    const list: unknown = JSON.parse(stored("help.recent", () => true, "[]"));
    return Array.isArray(list) ? list.filter((v): v is string => typeof v === "string") : [];
  } catch {
    return [];
  }
}

export function remember(id: string) {
  store("help.recent", JSON.stringify([id, ...recent().filter((r) => r !== id)].slice(0, MOST_RECENT)));
}

export interface HelpRequest {
  /** Kommandoen som skal vises først. */
  topic?: string;
  /** Feltet hjelpen ble åpnet fra; eksempler settes inn der. */
  origin?: HTMLInputElement;
}

export const [helpRequest, setHelpRequest] = createSignal<HelpRequest>();

let last: HTMLInputElement | undefined;
export const touched = (input: HTMLInputElement) => void (last = input);

/** Vis hjelpen, for kommandoen under markøren når den åpnes fra et felt. */
export async function openHelp(input?: HTMLInputElement) {
  const origin = input ?? (last?.isConnected ? last : undefined);
  let topic: string | undefined;
  if (input) {
    try {
      const found = await helpApi.commandAt(input.value, input.selectionStart ?? input.value.length);
      topic = found?.name;
    } catch (reason) {
      fail(reason);
    }
  }
  setHelpRequest({ topic, origin });
}

/** Settes mens koden selv skriver i et felt, så det ikke regnes som inntasting. */
export let writing = false;

/** Erstatt `from`..`to` og la panelet få vite om det, som ved inntasting. */
export function write(input: HTMLInputElement, text: string, from: number, to: number) {
  writing = true;
  try {
    input.setRangeText(text, from, to, "end");
    input.dispatchEvent(new Event("input", { bubbles: true }));
  } finally {
    writing = false;
  }
}

const frame = () => new Promise((done) => requestAnimationFrame(done));

function mainInput(field: Field) {
  const selector: Record<Field, string> = {
    algebra: '.input-row input[data-complete="algebra"]',
    cas: 'input[data-complete="cas"]',
    calculator: 'input[data-complete="calculator"]',
    sheet: 'input[data-complete="sheet"]',
  };
  // I CAS er det den tomme raden nederst.
  return [...document.querySelectorAll<HTMLInputElement>(selector[field])].at(-1);
}

/** Sett en eksempellinje inn i feltet den hører til, og vis panelet hvis det er skjult. */
export async function insertLine(line: string, field: Field, origin?: HTMLInputElement) {
  const same = origin?.isConnected && fieldOf(origin) === field;
  let input = same ? origin : mainInput(field);
  if (!input) {
    if (!panels().includes(field)) togglePanel(field);
    await frame();
    input = mainInput(field);
  }
  if (!input) return;
  input.focus();
  const text = field === "sheet" ? `=${line}` : line;
  write(input, text, 0, input.value.length);
  input.setSelectionRange(text.length, text.length);
}
