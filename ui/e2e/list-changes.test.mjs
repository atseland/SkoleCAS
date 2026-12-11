// Flettingen av objektene og radene fra `ui_snapshot` (ui/src/listChanges.ts). Trenger verken
// motor eller nettleser. Endringene lages her etter reglene i crates/skolecas-api/src/snapshot.rs;
// motorens side av det samme prøves der (`snapshot::differential`).
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { applyObjects, applyRows, OutOfStep } from "../src/listChanges.ts";

const object = (id, text = `o${id}`) => ({ id, text });
const row = (input) => ({ input });

/** Endringene fra `before` til `after` slik motoren lager dem. */
function objectChanges(before, after) {
  const was = new Map(before.map((o) => [o.id, JSON.stringify(o)]));
  const now = new Set(after.map((o) => o.id));
  const removed = before.map((o) => o.id).filter((id) => !now.has(id));
  const changed = after.filter((o) => was.get(o.id) !== JSON.stringify(o));
  const follows = [
    ...before.map((o) => o.id).filter((id) => now.has(id)),
    ...after.map((o) => o.id).filter((id) => !was.has(id)),
  ];
  const ids = after.map((o) => o.id);
  const order = follows.join() === ids.join() ? null : ids;
  return { kind: "changes", changed, removed, order };
}

function rowChanges(before, after) {
  const changed = after
    .map((r, index) => ({ index, row: r }))
    .filter(({ index, row }) => JSON.stringify(before[index]) !== JSON.stringify(row));
  return { kind: "changes", len: after.length, changed };
}

/** Små, faste tilfeldige tall (splitmix64 i 32 bit holder her). */
function dice(seed) {
  let s = seed >>> 0;
  return (n) => {
    s = (s + 0x9e3779b9) >>> 0;
    let z = s;
    z = Math.imul(z ^ (z >>> 16), 0x85ebca6b) >>> 0;
    z = Math.imul(z ^ (z >>> 13), 0xc2b2ae35) >>> 0;
    return ((z ^ (z >>> 16)) >>> 0) % n;
  };
}

describe("applyObjects", () => {
  it("beholder det uendrede og gir samme liste når ingenting er endret", () => {
    const shown = [object(1), object(2), object(3)];
    const next = [object(1), object(2, "endret"), object(3), object(4)];
    const merged = applyObjects(shown, objectChanges(shown, next));
    assert.deepEqual(merged, next);
    assert.equal(merged[0], shown[0]);
    assert.equal(merged[2], shown[2]);
    assert.equal(applyObjects(shown, objectChanges(shown, shown)), shown);
  });

  it("følger en ny rekkefølge og tar bort det som er borte", () => {
    const shown = [object(1), object(2), object(3)];
    for (const next of [
      [object(2), object(1), object(3)],
      [object(5), object(1), object(3)],
      [object(3), object(1, "ny")],
    ]) {
      assert.deepEqual(applyObjects(shown, objectChanges(shown, next)), next);
    }
  });

  it("avviser endringer som ikke passer", () => {
    const shown = [object(1)];
    const changes = (fields) => ({
      kind: "changes",
      changed: [],
      removed: [],
      order: null,
      ...fields,
    });
    assert.throws(() => applyObjects(shown, changes({ removed: [9] })), OutOfStep);
    assert.throws(() => applyObjects(shown, changes({ order: [1, 2] })), OutOfStep);
    assert.throws(() => applyObjects(shown, changes({ order: [2] })), OutOfStep);
  });

  it("gir hele lista som den er", () => {
    const items = [object(1)];
    assert.equal(applyObjects([object(2)], { kind: "all", items }), items);
  });

  it("gir samme liste som motoren etter tilfeldige endringer", () => {
    for (let seed = 1; seed <= 200; seed++) {
      const roll = dice(seed);
      let truth = [];
      let shown = [];
      let next = 1;
      for (let step = 0; step < 40; step++) {
        const after = truth.map((o) => (roll(4) === 0 ? object(o.id, `v${roll(9)}`) : o));
        const kept = after.filter(() => roll(6) !== 0);
        for (let i = roll(3); i > 0; i--) kept.splice(roll(kept.length + 1), 0, object(next++));
        if (roll(5) === 0 && kept.length > 1) kept.reverse();
        shown = applyObjects(shown, objectChanges(truth, kept));
        truth = kept;
        assert.deepEqual(shown, truth, `frø ${seed}, steg ${step}`);
      }
    }
  });
});

describe("applyRows", () => {
  it("setter radene på plassen sin og korter av eller forlenger", () => {
    const shown = [row("a"), row("b"), row("c")];
    for (const next of [
      [row("a"), row("x"), row("c"), row("d")],
      [row("a")],
      [],
      [row("q"), row("b"), row("c")],
    ]) {
      const merged = applyRows(shown, rowChanges(shown, next));
      assert.deepEqual(merged, next);
      if (next[0]?.input === "a") assert.equal(merged[0], shown[0]);
    }
    assert.equal(applyRows(shown, rowChanges(shown, shown)), shown);
  });

  it("avviser en ny rad som mangler og en plass utenfor lista", () => {
    assert.throws(() => applyRows([row("a")], { kind: "changes", len: 3, changed: [] }), OutOfStep);
    const outside = { kind: "changes", len: 1, changed: [{ index: 1, row: row("b") }] };
    assert.throws(() => applyRows([row("a")], outside), OutOfStep);
  });
});
