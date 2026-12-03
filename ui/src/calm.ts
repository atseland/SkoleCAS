// Er noe i bevegelse, altså dras eller animeres? Da holdes henting som ikke trenger å følge hvert
// bilde; den gjøres én gang når bevegelsen er over. state.ts melder fra.
import { createSignal } from "solid-js";

export const [dragging, setDragging] = createSignal(false);
export const [animating, setAnimating] = createSignal(false);
export const inMotion = () => dragging() || animating();
