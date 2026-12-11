# En e2e-kjoering i VM-en, sendt av kjor.sh. JOB og FILES byttes ut av kjor.sh (bare [A-Za-z0-9._/-]).
# Testene, appen og ui-filene ligger i Shared\kjoringer\JOB, saa to innsendinger ikke deler filer.
# Node og avhengighetene fra ui/pnpm-lock.yaml legges i C:\e2e foerste gang (uten installasjonsskript,
# saa Pyodide hentes ikke); appen og testene kopieres til lokal disk foer kjoeringen.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$share = Resolve-Path "$PSScriptRoot\..\.."
$data = "$share\kjoringer\JOB"
$exe = 'C:\e2e\skolecas-app-e2e.exe'
$node = 'v26.15.0'

# Bare appen denne koeen starter (full sti), aldri andre prosesser med samme navn.
function Get-OurApp { Get-Process skolecas-app-e2e -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } }

New-Item -ItemType Directory -Force C:\e2e\ui | Out-Null
if (-not (Test-Path C:\e2e\node\node.exe)) {
  Invoke-WebRequest -UseBasicParsing "https://nodejs.org/dist/$node/node-$node-win-x64.zip" -OutFile C:\e2e\node.zip
  Expand-Archive C:\e2e\node.zip C:\e2e -Force
  Rename-Item "C:\e2e\node-$node-win-x64" node
  Remove-Item C:\e2e\node.zip
}
$env:Path = "C:\e2e\node;$env:Path"

$lock = (Get-FileHash "$data\ui\pnpm-lock.yaml").Hash
if (-not (Test-Path C:\e2e\ui\node_modules) -or ((Get-Content C:\e2e\lock.hash -ErrorAction SilentlyContinue) -ne $lock)) {
  Copy-Item "$data\ui\*" C:\e2e\ui -Force
  Set-Location C:\e2e\ui
  cmd /c "npx -y pnpm@12.25.1 install --frozen-lockfile --ignore-scripts 2>&1"
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  Set-Content C:\e2e\lock.hash $lock
}

Get-OurApp | Stop-Process -Force
if (Test-Path C:\e2e\ui\e2e-app) { Remove-Item -Recurse -Force C:\e2e\ui\e2e-app }
Copy-Item -Recurse "$data\e2e-app" C:\e2e\ui\e2e-app
Copy-Item -Force "$data\skolecas-app-e2e.exe" $exe
Copy-Item -Force "$data\NOTICE" C:\e2e\NOTICE
$want = (Get-Content "$data\sha256").Trim()
$have = (Get-FileHash $exe).Hash.ToLower()
if ($have -ne $want) { "appen har feil sha256: $have, ventet $want"; exit 4 }
"app sha256 $have"

$env:E2E_APP_BIN = $exe
Set-Location C:\e2e\ui
$ErrorActionPreference = 'Continue'
cmd /c "node --test --test-concurrency=1 FILES 2>&1"
$code = $LASTEXITCODE

if (Test-Path C:\e2e\ui\e2e-app\skjermbilder) { Copy-Item -Recurse C:\e2e\ui\e2e-app\skjermbilder "$data\skjermbilder" }
$left = Get-OurApp
if ($left) { "appen kjoerer fortsatt etter testene: $($left.Id -join ', ')"; $left | Stop-Process -Force; if ($code -eq 0) { $code = 3 } }
exit $code
