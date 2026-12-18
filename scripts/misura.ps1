# Misure di Schermo: dimensione exe, RAM e CPU a riposo (processo residente),
# avvio a freddo della finestra (figlio --ui info) e dell'editor con una
# cattura SINTETICA (testdata\schermo\sessione_intero.bin, niente schermo reale).
# Uso: powershell -ExecutionPolicy Bypass -File scripts\misura.ps1 [-Exe percorso]
# Limiti AGENTS: avvio finestra <= 1,5 s, installer <= 10 MB, RAM picco <= 300 MB.
param([string]$Exe = "")
$ErrorActionPreference = "Continue"
$root = Split-Path $PSScriptRoot -Parent
if (-not $Exe) {
    $cand = @((Join-Path $root "eseguibile\schermo.exe"), (Join-Path $root "target\release\schermo.exe"),
              "$env:USERPROFILE\.cargo-target\schermo\release\schermo.exe")
    $Exe = $cand | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $Exe -or -not (Test-Path $Exe)) { Write-Host "Eseguibile non trovato. Prima: cargo build --release"; exit 1 }
if (Get-Process -Name schermo -ErrorAction SilentlyContinue) {
    Write-Host "Schermo e' gia' in esecuzione: chiudilo (menu dell'icona > Esci) e rilancia la misura."; exit 1
}
$mb = [math]::Round((Get-Item $Exe).Length / 1MB, 2)
Write-Host ("DIMENSIONE EXE: {0} MB (installer <= 10 MB dopo la compressione Inno)" -f $mb)

# 1) Residente a riposo.
$p = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds 4
$p.Refresh()
if ($p.HasExited) { Write-Host "Il residente e' terminato subito (codice $($p.ExitCode))."; exit 1 }
$ram = [math]::Round($p.WorkingSet64 / 1MB, 1)
$priv = [math]::Round($p.PrivateMemorySize64 / 1MB, 1)
$c0 = $p.TotalProcessorTime.TotalMilliseconds
Start-Sleep -Seconds 10
$p.Refresh()
$cpu = [math]::Round(($p.TotalProcessorTime.TotalMilliseconds - $c0) / 10000 * 100, 3)
Write-Host ("RESIDENTE A RIPOSO: working set {0} MB, memoria privata {1} MB, CPU {2} % su 10 s (thread: {3})" -f $ram, $priv, $cpu, $p.Threads.Count)
Stop-Process -Id $p.Id -Force

# 2) Avvio a freddo della finestra Informazioni.
function Misura-Figlio($args2, $stdinFile) {
    # Il file di cattura va su stdin con -RedirectStandardInput: scrivere da .NET aggiungerebbe un BOM.
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    if ($stdinFile) { $q = Start-Process -FilePath $Exe -ArgumentList $args2 -RedirectStandardInput $stdinFile -PassThru }
    else { $q = Start-Process -FilePath $Exe -ArgumentList $args2 -PassThru }
    $pronta = $false
    while ($sw.Elapsed.TotalSeconds -lt 10) {
        Start-Sleep -Milliseconds 50; $q.Refresh()
        if ($q.HasExited) { break }
        if ($q.MainWindowHandle -ne 0) { $pronta = $true; break }
    }
    $t = [math]::Round($sw.Elapsed.TotalSeconds, 2)
    Start-Sleep -Milliseconds 2500; $q.Refresh()
    $r = if ($q.HasExited) { 0 } else { [math]::Round($q.WorkingSet64 / 1MB, 1) }
    $uscito = $q.HasExited
    if (-not $q.HasExited) { Stop-Process -Id $q.Id -Force }
    return @{ t = $t; pronta = $pronta; ram = $r; uscito = $uscito }
}
$i = Misura-Figlio "--ui info" $null
Write-Host ("FINESTRA INFORMAZIONI: {0} s (pronta: {1}, uscita anticipata: {2}), RAM {3} MB (limite 1,5 s)" -f $i.t, $i.pronta, $i.uscito, $i.ram)
$bin = Join-Path $root "testdata\schermo\sessione_intero.bin"
if (Test-Path $bin) {
    $e = Misura-Figlio "--ui intero" $bin
    Write-Host ("EDITOR (cattura sintetica 960x540): {0} s (pronta: {1}, uscita anticipata: {2}), RAM {3} MB" -f $e.t, $e.pronta, $e.uscito, $e.ram)
} else { Write-Host "Manca $bin : esegui cargo run --bin genera_testdata" }

# 3) Installer, se gia' compilato.
$setup = Join-Path $root "dist\schermo-setup.exe"
if (Test-Path $setup) { Write-Host ("INSTALLER: {0} MB (limite 10 MB)" -f [math]::Round((Get-Item $setup).Length / 1MB, 2)) }
else { Write-Host "INSTALLER: non compilato (serve Inno Setup: ISCC.exe installer\schermo.iss)" }
Write-Host "Fatto."

