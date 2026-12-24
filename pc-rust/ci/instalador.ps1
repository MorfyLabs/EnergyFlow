# Gera o instalador e o arquivo que o programa consulta para se atualizar.
$ErrorActionPreference = "Stop"
# o tema escuro do instalador precisa do Inno Setup 6.7 ou mais novo
choco upgrade innosetup -y --no-progress
$iscc = "${env:ProgramFiles(x86)}\Inno Setup 7\ISCC.exe", "$env:ProgramFiles\Inno Setup 7\ISCC.exe",
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" | Where-Object { Test-Path $_ } | Select-Object -First 1
$versao = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
& $iscc /Q "/DVersao=$versao" instalador\instalador.iss
if ($LASTEXITCODE) { throw "falha no Inno Setup" }
$soma = (Get-FileHash saida\EnergyFlow-Setup.exe -Algorithm SHA256).Hash.ToLower()
@{ versao = $versao; sha256 = $soma; notas = ""
   url = "https://github.com/MorfyLabs/EnergyFlow/releases/latest/download/EnergyFlow-Setup.exe"
} | ConvertTo-Json | Set-Content -Encoding utf8 saida\atualizacao-pc.json
