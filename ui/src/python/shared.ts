// Delt minne mellom hovedtråden og Python-workeren.
//
// WKWebView (Tauri på macOS) har ikke den globale `SharedArrayBuffer`, selv når vinduet er
// cross-origin-isolert. Delt WebAssembly-minne virker likevel der og gir en ekte SharedArrayBuffer
// med Atomics.wait/notify (bekreftet i spike/tauri). Derfor prøves begge.

const PAGE = 64 * 1024;

/** Et delt minneområde på minst `bytes` byte, eller null når vinduet ikke kan dele minne. */
export function sharedMemory(bytes: number): SharedArrayBuffer | null {
  if (globalThis.crossOriginIsolated !== true) return null;
  if (typeof SharedArrayBuffer === "function") return new SharedArrayBuffer(bytes);
  try {
    const pages = Math.ceil(bytes / PAGE);
    return new WebAssembly.Memory({ initial: pages, maximum: pages, shared: true })
      .buffer as unknown as SharedArrayBuffer;
  } catch {
    return null;
  }
}
