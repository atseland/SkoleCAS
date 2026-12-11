// Delt tilstand for autoforslag og kommandohjelp: hvilke felt som har forslag, hva brukeren nylig
// har valgt, og om hjelpen er framme.
import { createSignal } from "solid-js";
import { helpApi, type Field } from "./helpApi";
import { drill, panels, setDrill, showPanel } from "./layout";
import { fail } from "./state";
import { recentHelp, setRecentHelp } from "./choices";

/** Feltene med autoforslag er merket `data-complete="<felt>"`. */
export const fieldInput = (node: unknown): HTMLInputElement | undefined =>
  node instanceof HTMLInputElement && node.dataset.complete && !node.closest("dialog")
    ? node
    : undefined;

export const fieldOf = (input: HTMLInputElement) => input.dataset.complete as Field;

const MOST_RECENT = 10;

export const recent = recentHelp;

export function remember(id: string) {
  setRecentHelp([id, ...recent().filter((r) => r !== id)].slice(0, MOST_RECENT));
}

export interface HelpRequest {
  /** Kommandoen som skal vises først. */
  topic?: string;
  /** Feltet hjelpen ble åpnet fra; eksempler settes inn der. */
  origin?: HTMLInputElement;
  /** Satt når hjelpen åpnes fra Python-editoren: bare Python-kategorien vises, og eksempler settes inn der. */
  python?: { query: string; insert: (code: string) => void };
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
      const found = await helpApi.commandAt(
        input.value,
        input.selectionStart ?? input.value.length,
      );
      topic = found?.name;
    } catch (reason) {
      fail(reason);
    }
  }
  setHelpRequest({ topic, origin });
}

/** Vis hjelpen for Python-editoren, med ordet ved markøren som søk. */
export function openPythonHelp(query: string, insert: (code: string) => void) {
  setHelpRequest({ python: { query, insert } });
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
  // Utforsk (`algebra`) er borte; det som hørte til der, skrives i CAS.
  const selector: Record<Field, string> = {
    algebra: 'input[data-complete="cas"]',
    cas: 'input[data-complete="cas"]',
    calculator: 'input[data-complete="calculator"]',
    sheet: 'input[data-complete="sheet"]',
  };
  // I CAS er det den tomme raden nederst.
  return [...document.querySelectorAll<HTMLInputElement>(selector[field])].at(-1);
}

/**
 * Feltet et eksempel settes inn i når hjelpen ikke er åpnet fra et felt. Utforsk (`algebra`) er
 * borte, og CAS tar alt den tok, så et eksempel derfra går til CAS.
 */
export function exampleField(fields: Field[]): Field {
  const [first] = fields;
  return first === "algebra" ? "cas" : first;
}

/** Sett en eksempellinje inn i feltet den hører til, og vis panelet hvis det er skjult. */
export async function insertLine(line: string, to: Field, origin?: HTMLInputElement) {
  const field = to === "algebra" ? "cas" : to;
  // CAS skjuler inntastingen mens Verditabell eller Steg for steg er åpen.
  if (field === "cas" && drill() !== undefined) {
    setDrill(undefined);
    await frame();
  }
  const same = origin?.isConnected && fieldOf(origin) === field;
  let input = same ? origin : mainInput(field);
  if (!input) {
    if (!panels().includes(field)) showPanel(field);
    await frame();
    input = mainInput(field);
  }
  if (!input) return;
  input.focus();
  const text = field === "sheet" ? `=${line}` : line;
  write(input, text, 0, input.value.length);
  input.setSelectionRange(text.length, text.length);
}
