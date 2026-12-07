// Tråd for selvtesten: venter med Atomics.wait på delt minne til hovedtråden vekker den.
self.onmessage = (e: MessageEvent<SharedArrayBuffer>) => {
  const cells = new Int32Array(e.data);
  self.postMessage("venter");
  const result = Atomics.wait(cells, 0, 0, 5000);
  self.postMessage(`${result === "timed-out" ? "tidsavbrudd" : "ok"}:${Atomics.load(cells, 1)}`);
};
