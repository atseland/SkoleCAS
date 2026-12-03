// Det som deles om grafikkvisningene utenfor dem.
import { createSignal } from "solid-js";

/** Synlig x-intervall i den sist tegnede grafikkvisningen. */
export const [visibleRange, setVisibleRange] = createSignal<[number, number]>([-10, 10]);
