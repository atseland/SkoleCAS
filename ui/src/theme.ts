import { createSignal } from "solid-js";
import { store, stored } from "./storage";

const THEMES = ["system", "light", "dark"] as const;
export type Theme = (typeof THEMES)[number];

const [theme, setTheme] = createSignal<Theme>(
  stored("theme", (v) => (THEMES as readonly string[]).includes(v), "system") as Theme,
);
const dark = window.matchMedia("(prefers-color-scheme: dark)");
const [systemDark, setSystemDark] = createSignal(dark.matches);
dark.addEventListener("change", (e) => setSystemDark(e.matches));

export { theme };

/** Endres når fargene endres, så lerretet kan tegnes på nytt. */
export const colors = () => (theme() === "system" ? (systemDark() ? "dark" : "light") : theme());

export function applyTheme() {
  const value = theme();
  if (value === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = value;
}

export function nextTheme() {
  const next = THEMES[(THEMES.indexOf(theme()) + 1) % THEMES.length];
  setTheme(next);
  store("theme", next);
  applyTheme();
}

// --- settings/export/exam ---
export { THEMES };

export function chooseTheme(next: Theme) {
  setTheme(next);
  store("theme", next);
  applyTheme();
}
// --- /settings/export/exam ---
