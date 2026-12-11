import { createSignal } from "solid-js";
import { rememberTheme, theme, THEMES, type Theme } from "./choices";

export { theme, type Theme };

const dark = window.matchMedia("(prefers-color-scheme: dark)");
const [systemDark, setSystemDark] = createSignal(dark.matches);
dark.addEventListener("change", (e) => {
  // CSS leser bare data-theme, så roten settes før signalet endres og lerretene tegnes på nytt.
  applyTheme();
  setSystemDark(e.matches);
});

/** Endres når fargene endres, så lerretet kan tegnes på nytt. */
export const colors = () => (theme() === "system" ? (systemDark() ? "dark" : "light") : theme());

/** Roten har alltid data-theme="light" eller "dark"; «som systemet» løses her med matchMedia. */
export function applyTheme(value: Theme = theme()) {
  document.documentElement.dataset.theme =
    value === "system" ? (dark.matches ? "dark" : "light") : value;
}

applyTheme();

export function nextTheme() {
  chooseTheme(THEMES[(THEMES.indexOf(theme()) + 1) % THEMES.length]);
}

export { THEMES };

export function chooseTheme(next: Theme) {
  // Fargene byttes i CSS før signalet settes: lerretene tegnes på nytt idet det endres, og skal
  // da lese de nye.
  applyTheme(next);
  rememberTheme(next);
}
