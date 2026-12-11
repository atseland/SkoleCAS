// Skriften og plassen til tekstene over 3D-lerretet, felles for visningen (overlay.ts) og bildet av
// den (snapshot.ts). Stilen følger 2D og designet (grafikk.md): tall i mono, navn i kursiv STIX.

export interface Mark {
  /** Skriftstørrelse i piksler. */
  size: number;
  weight: number;
  italic: boolean;
  /** Skriften: brødtekst, mono (tall på aksene) eller STIX (navn). */
  face: "body" | "mono" | "matte";
  /** Fra punktet til tekstens øvre venstre hjørne, i piksler. */
  dx: number;
  dy: number;
  /** Klassene i designet (components.css) for lappen bak teksten. */
  className: string;
}

export const MARKS = {
  /** Tallene på aksene. */
  tick: {
    size: 14,
    weight: 400,
    italic: false,
    face: "mono",
    dx: -4,
    dy: 8,
    className: "g-lapp g-tall-h",
  },
  /** Aksenavn og navn på objekter (f, k, K). */
  name: {
    size: 24,
    weight: 400,
    italic: true,
    face: "matte",
    dx: 8,
    dy: -26,
    className: "g-lapp g-navn-h",
  },
  /** Navn på punkter. */
  point: {
    size: 21,
    weight: 400,
    italic: true,
    face: "matte",
    dx: 8,
    dy: -30,
    className: "g-lapp g-punkt-h",
  },
} as const satisfies Record<string, Mark>;

/** Merket til en tekst: tall på aksene, ellers navn. */
export function markOf(color: string): Mark {
  return color === "--axis-label" ? MARKS.tick : MARKS.name;
}
