# EnergyFlow

Monitor de um nobreak de roteador com bateria Li-ion 3S, usando ESP32-S3 SuperMini e um app Android.

- `nobreak_esp32/`: firmware (Arduino IDE), com atualização pelo Wi-Fi (OTA) e histórico gravado no ESP32
- `app/`: código do app Android
- `Nobreak.apk`: app compilado (versão 9.0)
- `LEIA-ME.txt`: ligação do sensor, gravação e uso do app

O app tem gráficos com zoom (1 h a 30 dias), resumo por semana e mês, eventos de queda de energia, alertas e exportação em CSV.

Antes de gravar, preencha `WIFI_NOME`, `WIFI_SENHA` e `OTA_SENHA` no topo do `.ino`.
