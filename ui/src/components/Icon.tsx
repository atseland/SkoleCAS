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
  rotateLeft: ["M5 12a7 7 0 1 0 3-5.7", "M8 3v4H4"],
  rotateRight: ["M19 12a7 7 0 1 1-3-5.7", "M16 3v4h4"],
  play: ["M8 5l11 7-11 7z"],
  pause: ["M9 5v14M15 5v14"],
  more: ["M6 12h.01M12 12h.01M18 12h.01"],
  close: ["M6 6l12 12M18 6L6 18"],
  sliders: ["M4 8h16M4 16h16", "M9 5v6M15 13v6"],
  theme: ["M12 4a8 8 0 1 0 0 16z", "M12 4a8 8 0 0 1 0 16"],
  layout: ["M4 5h16v14H4z", "M10 5v14M10 12h10"],
  // Verktøy
  move: ["M6 3.5 18 11l-5.5 1.5L10 18z"],
  point: ["M8.5 12a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0 -7 0"],
  intersect: ["M4 4l16 16M20 4 4 20M9.4 12a2.6 2.6 0 1 0 5.2 0a2.6 2.6 0 1 0 -5.2 0"],
  midpoint: ["M4 18 20 6M9.4 12a2.6 2.6 0 1 0 5.2 0a2.6 2.6 0 1 0 -5.2 0"],
  line: ["M2 20 22 4"],
  segment: ["M6 18 18 6M3 18a2 2 0 1 0 4 0a2 2 0 1 0 -4 0M17 6a2 2 0 1 0 4 0a2 2 0 1 0 -4 0"],
  ray: ["M6.6 16.8 22 5M3 18a2 2 0 1 0 4 0a2 2 0 1 0 -4 0"],
  perpendicular: ["M3 20h18M12 20V4M12 16h4v4"],
  parallel: ["M3 15 15 3M9 21 21 9"],
  circle: ["M4 12a8 8 0 1 0 16 0a8 8 0 1 0 -16 0M11 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0"],
  polygon: ["M12 3l9 7-3.5 10h-11L3 10z"],
  pointOnObject: ["M3 18C8 7 15 6 21 11M7 10.5a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0"],
  segmentFixed: ["M5 15h14", "M5 12v6M19 12v6", "M9 7h6"],
  vector: ["M5 19 19 5M11 5h8v8"],
  perpBisector: ["M3 14h18M12 4v16M7 12v4M17 12v4"],
  angleBisector: ["M4 20h16M4 20 17 7M4 20l16-7"],
  tangents: ["M13 13a5 5 0 1 0 .01 0", "M3 11L17 4M3 11l9 10"],
  regularPolygon: ["M12 3l8.5 6.2-3.3 10H6.8l-3.3-10z", "M12 12h.01"],
  circleRadius: ["M12 4a8 8 0 1 0 .01 0", "M12 12h8"],
  circle3: ["M12 4a8 8 0 1 0 .01 0", "M12 4h.01M5 16h.01M19 16h.01"],
  ellipse: ["M3 12c0-3.3 4-6 9-6s9 2.7 9 6-4 6-9 6-9-2.7-9-6z", "M8 12h.01M16 12h.01"],
  hyperbola: ["M4 4c6 5 6 11 0 16", "M20 4c-6 5-6 11 0 16", "M5 12h.01M19 12h.01"],
  parabola: ["M5 3c2 17 12 17 14 0", "M3 21h18", "M12 10h.01"],
  conic5: [
    "M4 15c-1.5-4 2-9 8-10s9 2 9 6-5 8-10 8-6-2-7-4z",
    "M6.5 8h.01M15 5.5h.01M21 11h.01M12 19h.01M4 15h.01",
  ],
  angle: ["M4 19h16M4 19 15 6M10 19a6 6 0 0 0-1.8-4.3"],
  distance: ["M4 17L18 7", "M3 13l4 6M15 3l4 6"],
  area: ["M4 19V7l9-3 7 8-3 7z", "M8 15l6-6M11 17l6-6"],
  slope: ["M4 19h16V6z", "M8 19v-3"],
  reflect: ["M12 3v18", "M9 7L3 17h6zM15 7l6 10h-6z"],
  rotate: ["M19 12a7 7 0 1 1-3-5.7", "M16 3v4h4"],
  translate: ["M3 12h13M12 7l5 5-5 5", "M21 5v14"],
  dilate: ["M4 20h8v-8H4z", "M4 12V4h16v16h-8", "M13 11l4-4M13 7h4v4"],
  protocol: ["M10 6h10M10 12h10M10 18h10", "M4 5l1 -1v4M4 11h2l-2 3h2M4 17h2v3H4"],
  median: ["M3 19h18L9 4z", "M9 4l3 15", "M12 19h.01"],
  centroid: ["M3 19h18L9 4z", "M10 14.5h.01", "M8 14.500a2 2 0 1 0 4 0a2 2 0 1 0-4 0"],
  circumcenter: ["M12 4a8 8 0 1 0 .01 0", "M12 4L5 16h14z", "M12 12h.01"],
  incenter: ["M2 20h20L12 3z", "M12 14h.01", "M10 14a2 2 0 1 0 4 0a2 2 0 1 0-4 0"],
  incircle: ["M2 20h20L12 3z", "M12 9a5.5 5.5 0 1 0 .01 0"],
  arc: ["M20 18A16 16 0 0 0 4 6", "M4 18h.01M20 18h.01M4 6h.01"],
  arc3: ["M3 17C5 5 19 5 21 17", "M3 17h.01M12 8h.01M21 17h.01"],
  sector: ["M4 19h16A16 16 0 0 0 4 3z"],
  sector3: ["M12 19L3 12C6 4 18 4 21 12z", "M12 6h.01"],
  semicircle: ["M3 17a9 9 0 0 1 18 0z", "M3 17h.01M21 17h.01"],
  compass: ["M12 5L6 20M12 5l6 15", "M12 3v2", "M8.5 14a8 8 0 0 0 7 0"],
  text: ["M5 6h14", "M12 6v13", "M9 19h6"],
  locus: ["M3 17c3-12 15-12 18 0", "M12 8h.01", "M5 20h.01M10 20h.01M15 20h.01M19 20h.01"],
  slider: ["M3 12h18", "M13 12a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0"],
  plane: ["M3 16l5-8h13l-5 8z"],
  sphere: ["M12 4a8 8 0 1 0 .01 0", "M4 12c0 4 16 4 16 0"],
  substitute: ["M4 8h10l-3-3M20 16H10l3 3"],
  normal: ["M3 19c5 0 5-13 9-13s4 13 9 13", "M3 21h18"],
  binomial: ["M5 20v-4M9.5 20v-10M14 20V6M18.5 20v-7"],
  prism: ["M4 8l6-4 10 3v10l-6 4-10-3z", "M4 8l10 3 6-4M14 11v10"],
  pyramid: ["M12 3L3 17l10 4 8-6z", "M12 3l1 18"],
  volume: ["M12 3l8 4.5v9L12 21l-8-4.5v-9z", "M4 7.5l8 4.5 8-4.5M12 12v9"],
} as const;

export type IconName = keyof typeof PATHS;

// Ikonnavn fra filer kan være ukjente.
export const iconOr = (name: string, fallback: IconName): IconName =>
  Object.hasOwn(PATHS, name) ? (name as IconName) : fallback;

/** Banen til et ikon som én tekst, for menyer (`MenuItem.icon`). */
export const iconPath = (name: string): string =>
  (PATHS[name as IconName] ?? PATHS.point).join(" ");

/** Ikonet i designsystemets stil (`.ik`: strek i `currentColor`), for knapper og rader. */
export function ToolIcon(props: { name: string }) {
  return (
    <svg class="ik" viewBox="0 0 24 24" aria-hidden="true">
      <path d={iconPath(props.name)} />
    </svg>
  );
}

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
      <rect
        x="0.5"
        y="0.5"
        width="31"
        height="31"
        rx="9"
        fill="#0d2044"
        stroke="#44b6ad"
        stroke-opacity="0.35"
      />
      <path
        d="M7 22c3.5 0 4.5-11 9-11s5.5 11 9 11"
        fill="none"
        stroke="#44b6ad"
        stroke-width="2.6"
        stroke-linecap="round"
      />
      <circle cx="16" cy="11" r="2.6" fill="#f1b555" />
    </svg>
  );
}
