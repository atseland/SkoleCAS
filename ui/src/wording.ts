// En melding som blir stående på skjermen. Den lagres som en funksjon og lages når den vises, så
// den følger med når språket byttes.
import { createSignal } from "solid-js";

/** En tekst på valgt språk. */
export type Wording = () => string;

/** Et signal for en melding; `say()` gir teksten, eller `undefined` når det ikke er noen. */
export function createWording(): [() => string | undefined, (next?: Wording) => void] {
  // Pakket inn, ellers ville Solid kalt funksjonen som en oppdatering av signalet.
  const [held, setHeld] = createSignal<{ say: Wording }>();
  // oxlint-disable-next-line solid/reactivity -- en accessor som gis tilbake; den leses der den brukes
  return [() => held()?.say(), (next) => void setHeld(next && { say: next })];
}
