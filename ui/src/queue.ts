// Felles hjelpere for rekkefølge: køer der svarene må komme i tur, og «nyeste vinner» der bare det
// siste spørsmålet teller. Feil og «hører svaret til dette dokumentet?» er kallerens ansvar.

/** En kø: oppgavene kjøres én om gangen, i den rekkefølgen de ble lagt inn. */
export interface Serial {
  <T>(task: () => T | Promise<T>): Promise<T>;
  /** Løses når alt som ligger i køen nå, er ferdig. Feiler aldri. */
  settled(): Promise<void>;
}

export function serial(): Serial {
  let tail: Promise<void> = Promise.resolve();
  const run = <T,>(task: () => T | Promise<T>): Promise<T> => {
    const done = tail.then(task);
    tail = done.then(ignore, ignore);
    return done;
  };
  return Object.assign(run, { settled: () => tail });
}

const ignore = () => {};
