# Jobbkoe i Windows-VM-en paa hermes (se kjor.sh). Startes med dobbeltklikk paa kjor-jobber.cmd i
# Shared, saa jobbene kjoerer i skrivebordsoekta (appvinduet trenger et skrivebord). Hver
# jobb\<navn>.ps1 kjoeres en gang; utskriften havner i jobb\<navn>.log og exit-koden i jobb\<navn>.ferdig.
# ASCII med vilje: PowerShell 5.1 leser skript uten BOM som ANSI.
$jobs = Join-Path $PSScriptRoot 'jobb'
$busy = Join-Path $jobs 'kjorer'
New-Item -ItemType Directory -Force $busy | Out-Null
Write-Host "Venter paa jobber i $jobs"
while ($true) {
  foreach ($job in Get-ChildItem $jobs -Filter *.ps1) {
    $name = $job.BaseName
    $script = Join-Path $busy $job.Name
    $log = Join-Path $jobs "$name.log"
    Move-Item $job.FullName $script -Force
    Write-Host "$(Get-Date -Format HH:mm:ss) start $name"
    cmd /c "powershell -NoProfile -ExecutionPolicy Bypass -File `"$script`" > `"$log`" 2>&1"
    $code = $LASTEXITCODE
    Set-Content (Join-Path $jobs "$name.ferdig") $code
    Write-Host "$(Get-Date -Format HH:mm:ss) ferdig $name ($code)"
  }
  Start-Sleep -Seconds 2
}
