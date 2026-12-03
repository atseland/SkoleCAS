import { createSignal } from "solid-js";
import { rememberTheme, theme, THEMES, type Theme } from "./choices";

export { theme, type Theme };

const dark = window.matchMedia("(prefers-color-scheme: dark)");
const [systemDark, setSystemDark] = createSignal(dark.matches);
dark.addEventListener("change", (e) => setSystemDark(e.matches));

/** Endres når fargene endres, så lerretet kan tegnes på nytt. */
export const colors = () => (theme() === "system" ? (systemDark() ? "dark" : "light") : theme());

export function applyTheme(value: Theme = theme()) {
  if (value === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = value;
}

export function nextTheme() {
  chooseTheme(THEMES[(THEMES.indexOf(theme()) + 1) % THEMES.length]);
}

// --- settings/export/exam ---
export { THEMES };

export function chooseTheme(next: Theme) {
  // Fargene byttes i CSS før signalet settes: lerretene tegnes på nytt idet det endres, og skal
  // da lese de nye.
  applyTheme(next);
  rememberTheme(next);
}
// --- /settings/export/exam ---
