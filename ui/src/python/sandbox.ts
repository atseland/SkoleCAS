// Sperren rundt elevkode i Python-workeren. Elevkode når workerens globale objekt via `js`-modulen
// i Pyodide, så alt som kan nå nettet eller lagre noe varig, fjernes her før første kjøring.
//
// Dette er forsvar i dybden: workeren får også CSP fra nettleseren (se `create_main_window` i
// src-tauri/src/lib.rs), som er den egentlige sperra mot nettet. Her fjernes i tillegg det
// CSP ikke dekker, først og fremst varig lagring, som aldri skal brukes (all lagring går via
// Rust, se store.ts).

/** Nettverk og nye tråder: elevkode skal ikke kunne sende eller hente noe utenfor appen. */
const REMOVED_NETWORK = [
  "WebSocket",
  "WebSocketStream",
  "EventSource",
  "WebTransport",
  "RTCPeerConnection",
  "importScripts",
  "Worker",
  "SharedWorker",
  "BroadcastChannel",
];

/** Varige lagre. Eksamen skal ikke kunne ta med data inn, og elevkode trenger dem aldri. */
const REMOVED_STORAGE = [
  "indexedDB",
  "IDBFactory",
  "caches",
  "CacheStorage",
  "Cache",
  "webkitRequestFileSystem",
  "webkitRequestFileSystemSync",
  "webkitResolveLocalFileSystemURL",
  "webkitResolveLocalFileSystemSyncURL",
  "FileSystemDirectoryHandle",
  "FileSystemFileHandle",
];

/** Egenskaper på `navigator` (WorkerNavigator.prototype). */
const REMOVED_NAVIGATOR = ["storage", "serviceWorker", "locks"];

/** Slett egenskapen der den bor, på objektet og alle prototyper, så den ikke finnes igjen lenger opp. */
function remove(target: object, name: string) {
  for (let object: object | null = target; object; object = Object.getPrototypeOf(object)) {
    if (!Object.getOwnPropertyDescriptor(object, name)) continue;
    try {
      if (Reflect.deleteProperty(object, name)) continue;
    } catch {
      // Faller tilbake til å overskrive under.
    }
    try {
      Object.defineProperty(object, name, {
        value: undefined,
        configurable: false,
        writable: false,
      });
    } catch {
      // Står igjen som skrivebeskyttet.
    }
  }
}

/** Samme opphav som workeren. `URL.origin` er `null` for tauri://, så skjema og vert sammenlignes. */
function sameOrigin(input: unknown): boolean {
  try {
    const text =
      typeof input === "object" && input !== null && "url" in input
        ? (input as Request).url
        : String(input);
    const url = new URL(text, self.location.href);
    return url.protocol === self.location.protocol && url.host === self.location.host;
  } catch {
    return false;
  }
}

const blocked = (what: string) => new TypeError(`${what} to another origin is blocked by SkoleCAS`);

/** Kall rett etter at Pyodide og skolepy-modulene er lastet, og før første elevkode. */
export function lockDown() {
  // Pyodide henter pakker fra samme opphav mens elevkode kjører, så fetch og XHR slipper
  // gjennom dit og ingen andre steder.
  const realFetch = globalThis.fetch.bind(globalThis);
  Object.defineProperty(globalThis, "fetch", {
    value: (input: RequestInfo | URL, init?: RequestInit) =>
      sameOrigin(input) ? realFetch(input, init) : Promise.reject(blocked("fetch")),
    configurable: false,
    writable: false,
  });
  if (typeof XMLHttpRequest !== "undefined") {
    // oxlint-disable-next-line typescript/unbound-method -- kalles med `open.call(this, …)` under
    const open = XMLHttpRequest.prototype.open as (...args: unknown[]) => void;
    Object.defineProperty(XMLHttpRequest.prototype, "open", {
      value(this: XMLHttpRequest, method: string, url: string | URL, ...rest: unknown[]) {
        if (!sameOrigin(url)) throw blocked("XMLHttpRequest");
        return open.call(this, method, url, ...rest);
      },
      configurable: false,
      writable: false,
    });
  }

  for (const name of [...REMOVED_NETWORK, ...REMOVED_STORAGE]) remove(globalThis, name);
  for (const name of REMOVED_NAVIGATOR) remove(globalThis.navigator, name);
}
