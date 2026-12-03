// Felles hjelpere for rekkefølge mot motoren. Feil og «hører svaret til dette dokumentet?» er
// kallerens ansvar; modulen har ingen avhengigheter.

const ignore = () => {};

/** En kø: oppgavene kjøres én om gangen, i den rekkefølgen de ble lagt inn. */
export interface Serial {
  <T>(task: () => T | Promise<T>): Promise<T>;
  /** Løses når alt som ligger i køen nå, er ferdig. Feiler aldri. */
  settled(): Promise<void>;
}

/** En oppgave som feiler, stopper ikke køen. */
export function serial(): Serial {
  let tail: Promise<void> = Promise.resolve();
  const run = <T,>(task: () => T | Promise<T>): Promise<T> => {
    const done = tail.then(task);
    tail = done.then(ignore, ignore);
    return done;
  };
  return Object.assign(run, { settled: () => tail });
}

export interface Coalescing<A extends unknown[]> {
  /** Be om en kjøring. Løses når alt som er bedt om, er kjørt. */
  (...args: A): Promise<void>;
  /** Løses når det ikke er noe mer å kjøre. */
  idle(): Promise<void>;
  /** Glem kjøringen som venter; den som pågår, gjøres ferdig. */
  drop(): void;
}

/**
 * Én kjøring om gangen, og bare den nyeste av dem som venter: kall som kommer mens `run` pågår,
 * erstatter hverandre. Til dra-bevegelser og henting av det som vises.
 */
export function coalescing<A extends unknown[]>(
  run: (...args: A) => Promise<unknown>,
): Coalescing<A> {
  let waiting: A | undefined;
  let draining: Promise<void> | undefined;
  async function drain() {
    try {
      while (waiting) {
        const next: A = waiting;
        waiting = undefined;
        await run(...next);
      }
    } finally {
      draining = undefined;
    }
  }
  const send = (...args: A) => {
    waiting = args;
    return (draining ??= drain());
  };
  return Object.assign(send, {
    idle: () => draining ?? Promise.resolve(),
    drop: () => void (waiting = undefined),
  });
}

/**
 * «Nyeste vinner» når flere spørsmål kan være underveis samtidig. Hvert kall gjør de tidligere
 * foreldet og gir en test på om svaret på dette fortsatt gjelder.
 */
export function newest(): () => () => boolean {
  let count = 0;
  return () => {
    const mine = ++count;
    return () => mine === count;
  };
}
