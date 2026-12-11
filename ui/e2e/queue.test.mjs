// De felles køene (ui/src/queue.ts). Trenger verken motor eller nettleser.
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { coalescing, newest, serial } from "../src/queue.ts";

/** Et løfte testen selv løser. */
const gate = () => {
  let open;
  const wait = new Promise((resolve) => (open = resolve));
  return { wait, open };
};

describe("serial", () => {
  it("kjører i rekkefølge og fortsetter etter en feil", async () => {
    const queue = serial();
    const seen = [];
    const slow = gate();
    const first = queue(async () => {
      await slow.wait;
      seen.push(1);
    });
    const second = queue(() => {
      throw new Error("nei");
    });
    const third = queue(() => seen.push(3));
    assert.deepEqual(seen, []);
    slow.open();
    await first;
    await assert.rejects(second, /nei/);
    await third;
    await queue.settled();
    assert.deepEqual(seen, [1, 3]);
  });
});

describe("coalescing", () => {
  it("hopper over alt unntatt det nyeste som venter", async () => {
    const seen = [];
    const slow = gate();
    const send = coalescing(async (value) => {
      if (value === 1) await slow.wait;
      seen.push(value);
    });
    const done = send(1);
    void send(2);
    void send(3);
    slow.open();
    await done;
    assert.deepEqual(seen, [1, 3]);
  });

  it("kan glemme det som venter, og virker igjen etter en feil", async () => {
    const seen = [];
    const send = coalescing(async (value) => {
      if (value === "feil") throw new Error(value);
      seen.push(value);
    });
    const done = send("a");
    void send("b");
    send.drop();
    await done;
    await assert.rejects(send("feil"), /feil/);
    await send("c");
    await send.idle();
    assert.deepEqual(seen, ["a", "c"]);
  });
});

describe("newest", () => {
  it("lar bare det siste spørsmålet gjelde", () => {
    const ask = newest();
    const first = ask();
    assert.ok(first());
    const second = ask();
    assert.ok(!first());
    assert.ok(second());
  });
});
