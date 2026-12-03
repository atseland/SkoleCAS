// Kameraet i 3D-visningen. Det ligger utenfor visningen, så det overlever at panelene bygges om,
// og kan lagres med dokumentet uten at 3D-koden lastes.
import { createSignal } from "solid-js";
import { HOME, type Orbit } from "./camera";

export const [orbit, setOrbit] = createSignal<Orbit>(HOME);

/** Vis kameraet dokumentet ble lagret med, eller utgangspunktet. */
export const restoreOrbit = (saved: Orbit | null | undefined) => setOrbit(saved ?? HOME);
