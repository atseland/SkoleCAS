// Funksjoner som er bevisst koblet ut. Koden beholdes; ikke slett, ikke slå på uten brukerens beslutning.
// Flaggene har typen `boolean`, ikke `false`, så grenene for «på» typesjekkes og ikke regnes som død kode.
import { EXAM_MODE_ENABLED as EXAM_MODE_IN_ENGINE } from "./generated/contract";

/** Egne verktøy («Lag nytt verktøy», «Administrer verktøy») er koblet ut etter brukerens beslutning
 * 2026-12-08. Koden, motoren og filformatfeltet er urørt. Avskrudd er inngangene i Arkiv og Alle verktøy
 * skjult, og listene over verktøy har ingen egne. */
export const CUSTOM_TOOLS_ENABLED: boolean = false;

/** Eksamensmodus. Flagget eies av motoren (`EXAM_MODE_ENABLED` i skolecas-api/src/contract.rs). */
export const EXAM_MODE_ENABLED: boolean = EXAM_MODE_IN_ENGINE;
