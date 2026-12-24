# Abre o programa de verdade no Windows, passa pelas telas e testa o instalador.
$ErrorActionPreference = "Stop"
. "$PSScriptRoot\comum.ps1"
Set-DisplayResolution -Width 1920 -Height 1080 -Force
$esp = Ligar-Esp
Configurar '{"ip": "127.0.0.1:8765", "pet": true, "pet_raio": 80, "pet_parado": true, "pet_x": 1650, "pet_y": 300}'

$p = Start-Process target\release\EnergyFlow.exe -PassThru
Start-Sleep -Seconds 10
Fotografar "$PWD\saida\1-inicio.png"
# as abas, na barra lateral (coordenadas da própria janela)
Clicar 78 154; Fotografar "$PWD\saida\2-graficos.png"
Clicar 78 203; Fotografar "$PWD\saida\3-eventos.png"
Clicar 78 252; Fotografar "$PWD\saida\4-ajustes.png"
Clicar 955 442; Start-Sleep 1; Fotografar "$PWD\saida\5-aviso.png"
Clicar 78 105

[Ef.U]::PostMessage((Janela), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null   # fechar
Start-Sleep -Seconds 2
if ($p.HasExited) { throw "fechar a janela encerrou o programa (devia ir para a bandeja)" }
if ([Ef.U]::IsWindowVisible((Janela))) { throw "a janela não escondeu" }
Fotografar "$PWD\saida\6-so-o-mascote.png"

Start-Process target\release\EnergyFlow.exe   # abrir de novo só mostra a janela
Start-Sleep -Seconds 3
if (-not [Ef.U]::IsWindowVisible((Janela))) { throw "a segunda abertura não mostrou a janela" }
if (@(Get-Process EnergyFlow).Count -ne 1) { throw "ficaram dois programas abertos" }

$log = Get-Content -Raw "$dados\energyflow.log"
Write-Output $log
if ($log -notmatch "pronto" -or $log -match "ERRO") { throw "o programa registrou erro" }
Stop-Process -Id $p.Id

# instalar, e instalar de novo por cima do programa aberto (como na atualização)
Instalar "saida\EnergyFlow-Setup.exe"
$instalado = "$env:LOCALAPPDATA\Programs\EnergyFlow\EnergyFlow.exe"
if (-not (Test-Path $instalado)) { throw "não instalou" }
Start-Sleep -Seconds 5
$antes = (Get-Process EnergyFlow).Id
Instalar "saida\EnergyFlow-Setup.exe"
Start-Sleep -Seconds 5
$depois = (Get-Process EnergyFlow).Id
if (-not $depois -or $depois -eq $antes) { throw "a atualização por cima não reabriu o programa" }
Stop-Process -Id $depois
Stop-Process -Id $esp.Id
