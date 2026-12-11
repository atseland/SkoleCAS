/**
 * Element `i` i `list`, eller `undefined` utenfor lista. Som `list[i]`, men typen sier at det kan
 * mangle (`noUncheckedIndexedAccess` er av, se docs/review/2026-12-11/lint-kartlegging.md L5).
 * Ulikt `Array.prototype.at` teller en negativ `i` ikke bakfra.
 */
export const itemAt = <T>(list: ArrayLike<T>, i: number): T | undefined => list[i];
