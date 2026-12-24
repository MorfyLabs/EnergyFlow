# Funções usadas nos testes do Windows.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Name U -Namespace Ef -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindow(string classe, string titulo);
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint msg, System.IntPtr w, System.IntPtr l);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr h);
'@

$dados = "$env:APPDATA\EnergyFlow"

# um ESP32 de mentira, neste computador mesmo
function Ligar-Esp {
    New-Item -ItemType Directory -Force "$env:TEMP\esp" | Out-Null
    '{"tensao": 11.9, "uptime": 280000}' | Set-Content -Encoding ascii "$env:TEMP\esp\api"
    $p = Start-Process python -ArgumentList "-m", "http.server", "8765", "--bind", "127.0.0.1", "--directory", "$env:TEMP\esp" -WindowStyle Hidden -PassThru
    Start-Sleep -Seconds 3
    if (-not (Invoke-WebRequest -UseBasicParsing http://127.0.0.1:8765/api).Content) { throw "o ESP32 de mentira não respondeu" }
    $p
}

function Configurar([string]$json) {
    New-Item -ItemType Directory -Force $dados | Out-Null
    $json | Set-Content -Encoding ascii "$dados\config.json"
}

function Fotografar([string]$arquivo) {
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $foto = New-Object System.Drawing.Bitmap $area.Width, $area.Height
    [System.Drawing.Graphics]::FromImage($foto).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
    New-Item -ItemType Directory -Force (Split-Path $arquivo) | Out-Null
    $foto.Save($arquivo)
}

# $null viraria um título vazio: é preciso o NullString para valer "qualquer título"
function Janela {
    $h = [Ef.U]::FindWindow("EnergyFlowJanela", [NullString]::Value)
    if ($h -eq [IntPtr]::Zero) { throw "não achei a janela do EnergyFlow" }
    $h
}

function Clicar([int]$x, [int]$y) {
    $h = Janela
    $onde = [IntPtr](($y -shl 16) -bor $x)
    [Ef.U]::PostMessage($h, 0x200, [IntPtr]::Zero, $onde) | Out-Null
    [Ef.U]::PostMessage($h, 0x201, [IntPtr]1, $onde) | Out-Null
    [Ef.U]::PostMessage($h, 0x202, [IntPtr]::Zero, $onde) | Out-Null
    Start-Sleep -Milliseconds 1500
}

# instala sem perguntar nada; o instalador reabre o app, então não dá para usar -Wait
function Instalar([string]$instalador) {
    $p = Start-Process $instalador -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART" -PassThru
    if (-not $p.WaitForExit(180000)) { throw "o instalador não terminou" }
    if ($p.ExitCode) { throw "o instalador falhou: $($p.ExitCode)" }
}
