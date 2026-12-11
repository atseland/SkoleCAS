// Fletter objektene og CAS-radene fra `ui_snapshot` inn i det som vises. Motoren sender hele lista
// eller bare det som er endret siden merket grensesnittet oppga (`crates/skolecas-api/src/
// snapshot.rs`, der reglene står; `apply_objects` og `apply_rows` der gjør det samme som her).
// Bare typer importeres, så `e2e/list-changes.test.mjs` kan laste fila direkte i Node.
import type { CasRow, CasRowList, ObjectDto, ObjectList } from "./generated/dto";

/** Endringene passer ikke med lista de skal flettes inn i; hent hele lista. */
export class OutOfStep extends Error {}

/**
 * `shown` med endringene i `next`. Det som er uendret, beholder referansen, og er ingenting
 * endret, er svaret `shown` selv. Hele lista (`all`) gis som den er; den som kaller, kan beholde
 * like elementer selv.
 */
export function applyObjects(shown: ObjectDto[], next: ObjectList): ObjectDto[] {
  if (next.kind === "all") return next.items;
  const { changed, removed, order } = next;
  if (!changed.length && !removed.length && !order) return shown;
  const had = new Set(shown.map((o) => o.id));
  for (const id of removed) if (!had.has(id)) throw new OutOfStep(`objekt ${id} finnes ikke`);
  const gone = new Set(removed);
  const replaced = new Map(changed.map((o) => [o.id, o]));
  const out: ObjectDto[] = [];
  for (const o of shown) if (!gone.has(o.id)) out.push(replaced.get(o.id) ?? o);
  for (const o of changed) if (!had.has(o.id)) out.push(o);
  if (!order) return out;
  const byId = new Map(out.map((o) => [o.id, o]));
  if (order.length !== out.length)
    throw new OutOfStep(`order: ${order.length} ids, ${out.length} objects`);
  return order.map((id) => {
    const o = byId.get(id);
    if (!o) throw new OutOfStep(`order: unknown id ${id}`);
    return o;
  });
}

/** Som [`applyObjects`], for radene: de står på plassen sin, og lista har lengden `len`. */
export function applyRows(shown: CasRow[], next: CasRowList): CasRow[] {
  if (next.kind === "all") return next.items;
  const { len, changed } = next;
  if (!changed.length && len === shown.length) return shown;
  const out: (CasRow | undefined)[] = shown.slice(0, len);
  out.length = len;
  for (const { index, row } of changed) {
    if (index >= len) throw new OutOfStep(`rad ${index} er utenfor lista`);
    out[index] = row;
  }
  // En løkke, ikke `some`: den hopper over hullene i lista.
  for (let i = 0; i < len; i++) if (out[i] === undefined) throw new OutOfStep(`rad ${i} mangler`);
  return out as CasRow[];
}
