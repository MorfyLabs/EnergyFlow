# EnergyFlow

Monitor de um nobreak de roteador com bateria Li-ion 3S, usando ESP32-S3 SuperMini e um app Android.

- `nobreak_esp32/`: firmware (Arduino IDE), com atualização pelo Wi-Fi (OTA)
- `app/`: código do app Android
- `Nobreak.apk`: app compilado
- `LEIA-ME.txt`: ligação do sensor, gravação e primeiro uso

Antes de gravar, preencha `WIFI_NOME`, `WIFI_SENHA` e `OTA_SENHA` no topo do `.ino`.
