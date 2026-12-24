# EnergyFlow

Monitor de um nobreak de roteador com bateria Li-ion 3S, usando ESP32-S3 SuperMini e um app Android.

- `nobreak_esp32/`: firmware (Arduino IDE), com atualização pelo Wi-Fi (OTA) e histórico gravado no ESP32
- `app/`: código do app Android
- `Nobreak.apk`: app compilado (versão 9.1, anterior ao visual novo)
- `LEIA-ME.txt`: ligação do sensor, gravação e uso do app

O app tem gráficos com zoom (1 h a 30 dias), resumo por semana e mês, eventos de queda de energia, alertas e exportação em CSV.

Antes de gravar, preencha `WIFI_NOME`, `WIFI_SENHA` e `OTA_SENHA` no topo do `.ino`.

## Compilar e publicar o app

`app/build.sh "o que mudou"` compila, assina e gera `app/saida/Nobreak.apk` e `app/saida/atualizacao.json`.
A chave de assinatura fica fora do repositório (veja as variáveis no topo do script).

O app procura atualização em `releases/latest/download/atualizacao.json` deste repositório, o que só funciona
se as releases forem públicas. Outro endereço https pode ser posto em Ajustes. Antes de publicar uma versão,
aumente `versionCode` e `versionName` no `AndroidManifest.xml`.
