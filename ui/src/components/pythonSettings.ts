// Visningsvalgene for Python-delappen. Lagringen ligger i python/store.ts; når `AppSettings.python`
// finnes i Rust, flyttes valgene dit (språk og tema står allerede i appens innstillinger).
import { createRoot, createSignal } from "solid-js";
import { recall as stored, remember as store } from "../python/store";
import type { Verbosity } from "../python/announcer";

export const FONT_SIZES = [12, 13, 14, 15, 16, 18, 20, 22, 24, 28, 32];
export type Layout = "auto" | "side" | "stacked";

/** Kodefeltets andel av bredden ved side ved side, i prosent. */
export const SPLIT_MIN = 25;
export const SPLIT_MAX = 75;

function setting<T extends string>(key: string, allowed: readonly T[], fallback: T) {
  const [value, set] = createSignal(stored(key, (v) => (allowed as readonly string[]).includes(v), fallback) as T);
  return [
    value,
    (next: T) => {
      set(() => next);
      store(key, next);
    },
  ] as const;
}

function toggle(key: string, fallback: boolean) {
  const [value, set] = setting(key, ["on", "off"] as const, fallback ? "on" : "off");
  return [() => value() === "on", (on: boolean) => set(on ? "on" : "off")] as const;
}

function number(key: string, valid: (n: number) => boolean, fallback: number) {
  const [value, set] = createSignal(Number(stored(key, (v) => valid(Number(v)), String(fallback))));
  return [
    value,
    (next: number) => {
      set(next);
      store(key, String(next));
    },
  ] as const;
}

const sizes = (n: number) => FONT_SIZES.includes(n);

export const settings = createRoot(() => {
  const [completion, setCompletion] = toggle("completion", true);
  const [keywords, setKeywords] = toggle("completionKeywords", true);
  const [liveCheck, setLiveCheck] = toggle("liveCheck", true);
  const [wrap, setWrap] = toggle("wrap", false);
  const [large, setLarge] = toggle("large", false);
  const [layout, setLayout] = setting<Layout>("layout", ["auto", "side", "stacked"], "auto");
  const [verbosity, setVerbosity] = setting<Verbosity>("verbosity", ["all", "summary", "status"], "summary");
  const [normalSize, setNormalSize] = number("fontSize", sizes, 15);
  // Storskjerm har sin egen skriftstørrelse, så bryteren alene gir lesbar tekst på tavla.
  const [largeSize, setLargeSize] = number("fontSizeLarge", sizes, 24);
  const [split, setSplit] = number("split", (n) => n >= SPLIT_MIN && n <= SPLIT_MAX, 50);
  return {
    completion,
    setCompletion,
    keywords,
    setKeywords,
    liveCheck,
    setLiveCheck,
    /** Storskjerm bryter alltid linjene. */
    wrap: () => wrap() || large(),
    wrapChoice: wrap,
    setWrap,
    large,
    setLarge,
    layout,
    setLayout,
    verbosity,
    setVerbosity,
    fontSize: () => (large() ? largeSize() : normalSize()),
    setFontSize: (size: number) => (large() ? setLargeSize(size) : setNormalSize(size)),
    split,
    setSplit,
  };
});
