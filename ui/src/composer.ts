// En tekst som en annen del av Utforsk vil ha inn i inntastingsfeltet nederst, f.eks. «Integral …»
// i Analyser-menyen. Feltet henter den, setter markøren etter den og tømmer forespørselen.
import { createSignal } from "solid-js";

export const [composerRequest, setComposerRequest] = createSignal<{ text: string }>();
export const fillComposer = (text: string) => setComposerRequest({ text });
