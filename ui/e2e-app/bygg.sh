#!/bin/sh
# Bygger den ekte appen for e2e-app/: debug-binær (ikke --release) med UI innebygd og WebDriver-pluginen.
# - `custom-protocol` gjør at binæren laster ui/dist i stedet for devUrl (localhost:1420).
# - `e2e-webdriver` tar med tauri-plugin-wdio-webdriver; featuren er avslått ellers (eksamensmodus).
# - TAURI_CONFIG gir testbygget en egen identifier, så hverken appdata eller webviewens lagring
#   (localStorage) er brukerens ekte. Ingen capability trengs: pluginen har ingen IPC-kommandoer.
set -e
cd "$(dirname "$0")/.."
pnpm build
cd ..
TAURI_CONFIG='{"identifier":"no.skolecas.desktop.e2e"}' \
  cargo build -p skolecas-app --features custom-protocol,e2e-webdriver
