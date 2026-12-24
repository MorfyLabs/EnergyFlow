# Temporário: compara o peso da versão em Python com a em Rust e testa a troca de uma pela outra.
$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"
Set-DisplayResolution -Width 1920 -Height 1080 -Force
$esp = Ligar-Esp
$pasta = "$env:LOCALAPPDATA\Programs\EnergyFlow"
$linhas = @("| Versão | Situação | Memória só dele | Memória total | CPU (um núcleo) |", "|---|---|---|---|---|")

function Medir([string]$versao, [string]$nome, [string]$config, [string[]]$argumentos) {
    Configurar $config
    $o = @{ PassThru = $true }
    if ($argumentos) { $o.ArgumentList = $argumentos }
    $p = Start-Process "$pasta\EnergyFlow.exe" @o
    Start-Sleep -Seconds 20
    $p.Refresh()
    $antes = $p.TotalProcessorTime.TotalSeconds
    Start-Sleep -Seconds 40
    $p.Refresh()
    if ($p.HasExited) { throw "$versao fechou sozinho em '$nome'" }
    $cpu = ($p.TotalProcessorTime.TotalSeconds - $antes) / 40 * 100
    $script:linhas += "| {0} | {1} | {2:N0} MB | {3:N0} MB | {4:N1}% |" -f $versao, $nome, ($p.PrivateMemorySize64 / 1MB), ($p.WorkingSet64 / 1MB), $cpu
    Fotografar "$PWD\saida\$versao-$($nome -replace ' ', '-').png"
    Stop-Process -Id $p.Id
    $p.WaitForExit()
}

foreach ($versao in "Python", "Rust") {
    Instalar "comparar\$versao\EnergyFlow-Setup.exe"
    Start-Sleep -Seconds 5
    Get-Process EnergyFlow -ErrorAction SilentlyContinue | Stop-Process
    Start-Sleep -Seconds 2
    if ($versao -eq "Rust" -and (Test-Path "$pasta\_internal")) { throw "sobrou o _internal do Python" }
    $instalador = (Get-Item "comparar\$versao\EnergyFlow-Setup.exe").Length / 1MB
    $disco = (Get-ChildItem $pasta -Recurse -File | Measure-Object Length -Sum).Sum / 1MB
    $linhas += "| {0} | instalador {1:N1} MB, instalado {2:N1} MB | | | |" -f $versao, $instalador, $disco
    Medir $versao "so na bandeja" '{"ip": "127.0.0.1:8765", "pet": false}' "--bandeja"
    Medir $versao "mascote solto parado" '{"ip": "127.0.0.1:8765", "pet": true, "pet_parado": true}' "--bandeja"
    Medir $versao "janela aberta" '{"ip": "127.0.0.1:8765", "pet": false}' @()
}

# quem tem a versão em Python aberta recebe a em Rust por cima
Instalar "comparar\Python\EnergyFlow-Setup.exe"
Start-Sleep -Seconds 8
$antes = (Get-Process EnergyFlow).Id
Instalar "comparar\Rust\EnergyFlow-Setup.exe"
Start-Sleep -Seconds 8
$depois = @(Get-Process EnergyFlow)
if ($depois.Count -ne 1 -or $depois[0].Id -eq $antes) { throw "a troca do Python pelo Rust não funcionou" }
if (Test-Path "$pasta\_internal") { throw "sobrou o _internal do Python" }
Stop-Process -Id $depois[0].Id
Stop-Process -Id $esp.Id

$linhas | Set-Content -Encoding utf8 saida\comparacao.md
$linhas | Add-Content -Encoding utf8 $env:GITHUB_STEP_SUMMARY
$linhas | Write-Output
