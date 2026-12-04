// Skriften og plassen til tekstene over 3D-lerretet, felles for visningen (overlay.ts) og bildet av
// den (snapshot.ts).

export interface Mark {
  /** Skriftstørrelse i piksler. */
  size: number;
  weight: number;
  /** Fra punktet til tekstens øvre venstre hjørne, i piksler. */
  dx: number;
  dy: number;
}

export const MARKS: Record<"label" | "point", Mark> = {
  label: { size: 12, weight: 400, dx: 3, dy: -8 },
  point: { size: 14, weight: 600, dx: 7, dy: -20 },
};
