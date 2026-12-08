# Prototype: Python-kjøringen i Tauri (fra SkolePy)

> Status: det prototypen viste, er bygget inn i appen: kjøringen i `ui/src/python/`, delt minne i `shared.ts`, CSP i `src-tauri/tauri.conf.json` og selvtesten i `src-tauri/src/selftest.rs`. `spike/tauri` finnes ikke i dette repoet. Windows og Linux er ikke testet her.

> Prototypen `spike/tauri` ble liggende i SkolePy-repoet og er ikke med i SkoleCAS. Teksten beholdes
> fordi den dokumenterer hva som ble bekreftet om WKWebView, CSP og delt minne. Selvtesten i den
> ekte appen står i `python-selvtest.md`.

`spike/tauri` er en liten Tauri 2-app som kjører den ekte Python-kjøringen fra `ui/src/python/` i
systemets webview, med samme type CSP som SkoleCAS. Nettsiden kjører en selvtest og sender
resultatet til Rust, som skriver det til terminalen og avslutter. Ingen inndata sendes til
skrivebordet.

```sh
pnpm -C ui pyodide                 # Pyodide-filene selvtesten bruker
pnpm -C spike/tauri install
pnpm -C spike/tauri build
cd spike/tauri/src-tauri && cargo run --features custom-protocol
```

Nettsiden bygges inn i binærfila ved kompilering: bygg `spike/tauri` på nytt før `cargo run`.

## Resultat (macOS, WKWebView, 3. desember 2026, sist kjørt etter turtle og filer)

| Sjekk | Resultat |
| --- | --- |
| Vinduet er cross-origin-isolert (`app.security.headers`) | ja |
| Global `SharedArrayBuffer` | **mangler** |
| Delt minne via `WebAssembly.Memory({ shared: true })`, `Atomics.wait`/`notify` mellom tråder | virker |
| WebAssembly under CSP med `'wasm-unsafe-eval'` | virker |
| `fetch` til et nettsted utenfor appen | blokkert av CSP |
| Synkron XHR fra worker til egen URL-protokoll i Rust | virker (reserve, trengs ikke nå) |
| Pyodide starter | ca. 0,8–1,2 s |
| print, input() | virker |
| Stopp: `KeyboardInterrupt` via delt minne | 0–1 ms |
| Stopp 20 ganger på rad (med signalet skrevet på nytt hvert 100 ms) | 20 av 20 uten omstart, høyst 0,2 s |
| Sanntidssjekk med Ruff (WASM) under samme CSP | virker, ca. 0,15 s første gang |
| turtle og filer i arbeidsmappen (CSV inn, tekstfil ut) | virker |
| matplotlib og scipy (første import, inkludert lasting) | ca. 1,4 og 1,6 s |
| Omstart av workeren (reserve) | ca. 0,9–1,2 s |

## Funn

1. **WKWebView mangler den globale `SharedArrayBuffer`**, selv når `crossOriginIsolated` er sann.
   Delt WebAssembly-minne virker likevel og gir samme type buffer, så `shared.ts` bruker det som
   reserve. Den synkrone XHR-kanalen til Rust var plan B og trengs ikke.
2. **Skjulte vinduer strupes.** Med `"visible": false` hang lasting av store filer (Pyodide, pakker)
   tilfeldig. Med synlig vindu gikk alt gjennom hver gang. I SkoleCAS er vinduet alltid synlig, men
   Python bør ikke startes i bakgrunnen før delappen faktisk vises.
3. **Windows (WebView2) og Linux (WebKitGTK) er ikke testet ennå.** WebView2 er Chromium og har
   `SharedArrayBuffer` når vinduet er isolert; WebKitGTK oppfører seg trolig som WKWebView. Kjør
   selvtesten der før integreringen.
