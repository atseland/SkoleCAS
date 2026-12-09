# En e2e-kjoering i VM-en, sendt av kjor.sh. FILES byttes ut med testfilene (relativt til ui/).
# Node og avhengighetene fra ui/pnpm-lock.yaml legges i C:\e2e foerste gang (uten installasjonsskript,
# saa Pyodide hentes ikke); appen og testene kopieres fra Shared til lokal disk foer kjoeringen.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$share = Resolve-Path "$PSScriptRoot\..\.."
$node = 'v26.15.0'
New-Item -ItemType Directory -Force C:\e2e\ui | Out-Null
if (-not (Test-Path C:\e2e\node\node.exe)) {
  Invoke-WebRequest -UseBasicParsing "https://nodejs.org/dist/$node/node-$node-win-x64.zip" -OutFile C:\e2e\node.zip
  Expand-Archive C:\e2e\node.zip C:\e2e -Force
  Rename-Item "C:\e2e\node-$node-win-x64" node
  Remove-Item C:\e2e\node.zip
}
$env:Path = "C:\e2e\node;$env:Path"
$ErrorActionPreference = 'Continue'

$lock = (Get-FileHash "$share\ui\pnpm-lock.yaml").Hash
if (-not (Test-Path C:\e2e\ui\node_modules) -or ((Get-Content C:\e2e\lock.hash -ErrorAction SilentlyContinue) -ne $lock)) {
  Copy-Item "$share\ui\*" C:\e2e\ui -Force
  Set-Location C:\e2e\ui
  cmd /c "npx -y pnpm@12.25.1 install --frozen-lockfile --ignore-scripts 2>&1"
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  Set-Content C:\e2e\lock.hash $lock
}

Get-Process skolecas-app-e2e -ErrorAction SilentlyContinue | Stop-Process -Force
Remove-Item -Recurse -Force C:\e2e\ui\e2e-app -ErrorAction SilentlyContinue
Copy-Item -Recurse "$share\e2e-app" C:\e2e\ui\e2e-app
Copy-Item -Force "$share\skolecas-app-e2e.exe" C:\e2e\skolecas-app-e2e.exe
"app sha256 $((Get-FileHash C:\e2e\skolecas-app-e2e.exe).Hash.ToLower())"
$env:E2E_APP_BIN = 'C:\e2e\skolecas-app-e2e.exe'
Set-Location C:\e2e\ui
cmd /c "node --test --test-concurrency=1 FILES 2>&1"
$code = $LASTEXITCODE

Remove-Item -Recurse -Force "$share\skjermbilder" -ErrorAction SilentlyContinue
if (Test-Path C:\e2e\ui\e2e-app\skjermbilder) { Copy-Item -Recurse C:\e2e\ui\e2e-app\skjermbilder "$share\skjermbilder" }
$left = Get-Process skolecas-app-e2e -ErrorAction SilentlyContinue
if ($left) { "appen kjoerer fortsatt etter testene: $($left.Id -join ', ')"; $left | Stop-Process -Force; if ($code -eq 0) { $code = 3 } }
exit $code
