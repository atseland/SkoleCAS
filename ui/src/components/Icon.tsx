// Egne, enkle strekikoner tegnet på et 24×24-rutenett.
import { For } from "solid-js";

const PATHS = {
  algebra: ["M5 7h6M5 17h6", "M8 4v6", "M14 9l5 6M19 9l-5 6"],
  tools: ["M4 19L13 5l7 14z", "M13 5v.01"],
  table: ["M4 5h16v14H4z", "M4 10h16M12 5v14"],
  sheet: ["M4 4h16v16H4z", "M4 9h16M4 14.5h16M9.5 4v16M15 4v16"],
  cas: ["M5 6h14", "M5 12h6M5 18h6", "M14 13h5M14 17h5"],
  keyboard: ["M3 6h18v12H3z", "M7 10h.01M11 10h.01M15 10h.01M8 14h8"],
  undo: ["M9 7L4 11l5 4", "M4 11h10a6 5 0 0 1 6 6"],
  redo: ["M15 7l5 4-5 4", "M20 11H10a6 5 0 0 0-6 6"],
  plus: ["M12 5v14M5 12h14"],
  minus: ["M5 12h14"],
  home: ["M4 12l8-7 8 7", "M7 10v9h10v-9"],
  play: ["M8 5l11 7-11 7z"],
  pause: ["M9 5v14M15 5v14"],
  more: ["M6 12h.01M12 12h.01M18 12h.01"],
  close: ["M6 6l12 12M18 6L6 18"],
  sliders: ["M4 8h16M4 16h16", "M9 5v6M15 13v6"],
  theme: ["M12 4a8 8 0 1 0 0 16z", "M12 4a8 8 0 0 1 0 16"],
  layout: ["M4 5h16v14H4z", "M10 5v14M10 12h10"],
  // Verktøy
  move: ["M7 4l11 8-5 1 3 6-3 1-3-6-3 4z"],
  point: ["M12 12h.01", "M12 8a4 4 0 1 0 .01 0"],
  intersect: ["M5 6l14 12M5 18L19 6", "M12 12h.01"],
  midpoint: ["M4 18L20 6", "M2 18a2 2 0 1 0 4 0a2 2 0 1 0-4 0", "M10 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0", "M18 6a2 2 0 1 0 4 0a2 2 0 1 0-4 0"],
  line: ["M2 20L22 4", "M6 15.2a2 2 0 1 0 4 0a2 2 0 1 0-4 0", "M14 8.8a2 2 0 1 0 4 0a2 2 0 1 0-4 0"],
  segment: ["M5 17L19 7", "M3 17a2 2 0 1 0 4 0a2 2 0 1 0-4 0", "M17 7a2 2 0 1 0 4 0a2 2 0 1 0-4 0"],
  ray: ["M5 17L22 5", "M3 17a2 2 0 1 0 4 0a2 2 0 1 0-4 0", "M11 11.4a2 2 0 1 0 4 0a2 2 0 1 0-4 0"],
  perpendicular: ["M4 18h16M12 18V4", "M12 14h4v4"],
  parallel: ["M3 14L17 5M7 20l14-9"],
  circle: ["M12 4a8 8 0 1 0 .01 0", "M12 12h.01"],
  polygon: ["M12 3l8 7-3 10H7L4 10z"],
  plane: ["M3 16l5-8h13l-5 8z"],
  sphere: ["M12 4a8 8 0 1 0 .01 0", "M4 12c0 4 16 4 16 0"],
  substitute: ["M4 8h10l-3-3M20 16H10l3 3"],
  normal: ["M3 19c5 0 5-13 9-13s4 13 9 13", "M3 21h18"],
  binomial: ["M5 20v-4M9.5 20v-10M14 20V6M18.5 20v-7"],
} as const;

export type IconName = keyof typeof PATHS;

export default function Icon(props: { name: string }) {
  return (
    <svg class="icon" viewBox="0 0 24 24" aria-hidden="true">
      <For each={PATHS[props.name as IconName] ?? PATHS.point}>{(d) => <path d={d} />}</For>
    </svg>
  );
}

export function Logo() {
  return (
    <svg class="logo" viewBox="0 0 32 32" aria-hidden="true">
      <rect width="32" height="32" rx="8" fill="var(--logo-bg)" />
      <path d="M6 7v19h20" fill="none" stroke="var(--logo-axis)" stroke-width="2" />
      <path d="M8 22C13 22 13 9 17 9s4 9 9 9" fill="none" stroke="#fff" stroke-width="2.5" />
      <circle cx="17" cy="9" r="3" fill="var(--logo-dot)" />
    </svg>
  );
}
