// Hvilke av dialogene for innstillinger, eksport, utskrift, eksamen og «Om SkoleCAS» som er framme.
import { createSignal } from "solid-js";
import { CUSTOM_TOOLS_ENABLED } from "./flags";
import { EXAM_MODE_ENABLED } from "./generated/contract";

export type AppDialog =
  | "settings"
  | "export"
  | "print"
  | "examStart"
  | "examEnd"
  | "toolCreate"
  | "toolManage"
  | "animation"
  | "about";

export const [dialog, setDialog] = createSignal<AppDialog>();

const COMMANDS: AppDialog[] = [
  "settings",
  "export",
  "print",
  "examStart",
  "examEnd",
  "toolCreate",
  "toolManage",
  "animation",
  "about",
];

/** Menyvalg som åpner en dialog. `false` for andre valg. */
export function dialogCommand(id: string): boolean {
  // Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07); `examEnd` virker som utgang.
  if (id === "examStart" && !EXAM_MODE_ENABLED) return false;
  // Egne verktøy er bevisst koblet ut (brukerens beslutning 2026-12-08); se CUSTOM_TOOLS_ENABLED.
  if ((id === "toolCreate" || id === "toolManage") && !CUSTOM_TOOLS_ENABLED) return false;
  const found = COMMANDS.find((c) => c === id);
  if (found) setDialog(found);
  return found !== undefined;
}
