import { readFileSync } from "node:fs";

// Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07). Koden beholdes for et
// senere spor med SEB. Ikke slett, ikke slå på uten brukerens beslutning.
// Testene som går gjennom den stengte inngangen, hoppes over med denne begrunnelsen så lenge
// EXAM_MODE_ENABLED er false. Slås flagget på, kjøres de (skip: false).

/** Leser flagget fra den genererte kontrakten, og kaster hvis det ikke finnes. */
function examModeEnabled() {
  const source = readFileSync(new URL("../src/generated/contract.ts", import.meta.url), "utf8");
  const found = /^export const EXAM_MODE_ENABLED = (true|false);$/m.exec(source);
  if (!found) throw new Error("fant ikke EXAM_MODE_ENABLED i ui/src/generated/contract.ts");
  return found[1] === "true";
}

export const EXAM_SKIP = examModeEnabled()
  ? false
  : "Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07); se EXAM_MODE_ENABLED";
