// Hvilke av dialogene for innstillinger, eksport, utskrift og eksamen som er framme.
import { createSignal } from "solid-js";
import { EXAM_MODE_ENABLED } from "./generated/contract";

export type AppDialog =
  | "settings"
  | "export"
  | "print"
  | "examStart"
  | "examEnd"
  | "toolCreate"
  | "toolManage"
  | "animation";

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
];

/** Menyvalg som åpner en dialog. `false` for andre valg. */
export function dialogCommand(id: string): boolean {
  // Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07); `examEnd` virker som utgang.
  if (id === "examStart" && !EXAM_MODE_ENABLED) return false;
  const found = COMMANDS.find((c) => c === id);
  if (found) setDialog(found);
  return found !== undefined;
}
