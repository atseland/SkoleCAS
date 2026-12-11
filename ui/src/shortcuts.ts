// Hurtigtaster per plattform (Windows, Mac, Chromebook), slik docs/design/system/hurtigtaster.md
// beskriver dem. Én kilde: menyer, verktøytips og `aria-keyshortcuts` bruker `shortcut`.
import { t } from "./i18n";

export type Platform = "windows" | "mac" | "chromebook";

export function platform(): Platform {
  // `userAgentData` finnes bare i Chromium-baserte motorer, og ikke i TS sin DOM-lib.
  const nav: (Navigator & { userAgentData?: { platform?: string } }) | undefined =
    typeof navigator === "undefined" ? undefined : navigator;
  const name = nav?.userAgentData?.platform || nav?.platform || nav?.userAgent || "";
  if (/CrOS|Chrome OS/i.test(nav?.userAgent ?? "") || /CrOS|Chrome OS/i.test(name))
    return "chromebook";
  if (/Mac|iPhone|iPad/i.test(name)) return "mac";
  return "windows";
}

/** Tasten på hver plattform, kompakt, og `aria-keyshortcuts` (Meta på Mac, ellers Control). */
interface Keys {
  windows: string;
  mac: string;
  chromebook: string;
  aria: string;
  ariaMac: string;
  /** Der Chromebook har en annen tast enn Windows (F1, F2). */
  ariaChromebook?: string;
}

const KEYS = {
  new: { windows: "Ctrl+N", mac: "⌘N", chromebook: "Ctrl+N", aria: "Control+N", ariaMac: "Meta+N" },
  open: {
    windows: "Ctrl+O",
    mac: "⌘O",
    chromebook: "Ctrl+O",
    aria: "Control+O",
    ariaMac: "Meta+O",
  },
  save: {
    windows: "Ctrl+S",
    mac: "⌘S",
    chromebook: "Ctrl+S",
    aria: "Control+S",
    ariaMac: "Meta+S",
  },
  saveAs: {
    windows: "Ctrl+Shift+S",
    mac: "⇧⌘S",
    chromebook: "Ctrl+Shift+S",
    aria: "Control+Shift+S",
    ariaMac: "Meta+Shift+S",
  },
  export: {
    windows: "Ctrl+E",
    mac: "⌘E",
    chromebook: "Ctrl+E",
    aria: "Control+E",
    ariaMac: "Meta+E",
  },
  print: {
    windows: "Ctrl+P",
    mac: "⌘P",
    chromebook: "Ctrl+P",
    aria: "Control+P",
    ariaMac: "Meta+P",
  },
  settings: {
    windows: "Ctrl+,",
    mac: "⌘,",
    chromebook: "Ctrl+,",
    aria: "Control+,",
    ariaMac: "Meta+,",
  },
  help: {
    windows: "F1",
    mac: "⇧⌘?",
    chromebook: "Search+1",
    aria: "F1",
    ariaMac: "Meta+Shift+?",
    ariaChromebook: "Meta+1",
  },
  undo: {
    windows: "Ctrl+Z",
    mac: "⌘Z",
    chromebook: "Ctrl+Z",
    aria: "Control+Z",
    ariaMac: "Meta+Z",
  },
  redo: {
    windows: "Ctrl+Y",
    mac: "⇧⌘Z",
    chromebook: "Ctrl+Shift+Z",
    aria: "Control+Y",
    ariaMac: "Meta+Shift+Z",
  },
  rename: {
    windows: "F2",
    mac: "↩",
    chromebook: "Search+2",
    aria: "F2",
    ariaMac: "Enter",
    ariaChromebook: "Meta+2",
  },
  duplicate: {
    windows: "Ctrl+D",
    mac: "⌘D",
    chromebook: "Ctrl+D",
    aria: "Control+D",
    ariaMac: "Meta+D",
  },
  properties: {
    windows: "Ctrl+I",
    mac: "⌘I",
    chromebook: "Ctrl+I",
    aria: "Control+I",
    ariaMac: "Meta+I",
  },
  delete: {
    windows: "Delete",
    mac: "⌫",
    chromebook: "Alt+Backspace",
    aria: "Delete",
    ariaMac: "Backspace",
    ariaChromebook: "Alt+Backspace",
  },
  run: {
    windows: "Ctrl+Enter",
    mac: "⌘↩",
    chromebook: "Ctrl+Enter",
    aria: "Control+Enter",
    ariaMac: "Meta+Enter",
  },
  cancelTool: { windows: "Esc", mac: "Esc", chromebook: "Esc", aria: "Escape", ariaMac: "Escape" },
  stop: {
    windows: "Ctrl+.",
    mac: "⌘.",
    chromebook: "Ctrl+.",
    aria: "Control+.",
    ariaMac: "Meta+.",
  },
} satisfies Record<string, Keys>;

export type ShortcutId = keyof typeof KEYS;

export interface Shortcut {
  /** Kompakt, for menyer: «Ctrl+Shift+S», «⇧⌘S». */
  shown: string;
  /** Med mellomrom rundt pluss, for verktøytips og løpende tekst: «Ctrl + Shift + S». */
  spaced: string;
  /** For `aria-keyshortcuts`. */
  keys: string;
}

export function shortcut(id: ShortcutId, on: Platform = platform()): Shortcut {
  const key: Keys = KEYS[id];
  const shown = on === "mac" ? key.mac : key[on];
  // «Søk» er tasten som heter Search på engelsk.
  const named = shown.replace("Search", t("shortcut.search"));
  return {
    shown: named,
    spaced: on === "mac" ? named : named.replace(/\+/g, " + "),
    keys: on === "mac" ? key.ariaMac : (on === "chromebook" && key.ariaChromebook) || key.aria,
  };
}

/** Verktøytips med hurtigtast: «Angre (Ctrl + Z)». */
export const withShortcut = (label: string, id: ShortcutId) => `${label} (${shortcut(id).spaced})`;

/** Mac: menylinjen i appen tar filhurtigtastene (se App.tsx). */
export const onMac = () => platform() === "mac";
