// Valg som huskes mellom øktene. Lagringen kan være stengt, så alt tåler at den svikter.
export function stored(key: string, valid: (value: string) => boolean, fallback: string): string {
  try {
    const value = localStorage.getItem(`skolecas.${key}`);
    return value !== null && valid(value) ? value : fallback;
  } catch {
    return fallback;
  }
}

export function store(key: string, value: string) {
  try {
    localStorage.setItem(`skolecas.${key}`, value);
  } catch {
    // Valget gjelder bare denne økten.
  }
}
