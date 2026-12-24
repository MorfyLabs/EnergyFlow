<div align="center">
  <img src="./.github/assets/energyflow-banner.webp" alt="EnergyFlow para Android, Windows e ESP32: carga, tensão e autonomia do nobreak ao vivo, alertas de falta de energia, gráficos, histórico, relatório e 11 mascotes. Funciona junto com o sensor ESP32-S3." width="100%" />

  <p><strong>Acompanhe o nobreak do seu roteador pelo celular e pelo computador.<br />ESP32-S3 medindo a bateria Li-ion 3S e um app fofo para ver tudo, no Android e no Windows.</strong></p>

  <p>
    <a href="https://github.com/MorfyLabs/EnergyFlow/releases/latest"><img src="https://img.shields.io/github/v/release/MorfyLabs/EnergyFlow?style=for-the-badge&logo=github&color=16a6a0" alt="Última versão" /></a>
    <img src="https://img.shields.io/badge/Android-7%2B-3DDC84?style=for-the-badge&logo=android&logoColor=white" alt="Android 7 ou mais novo" />
    <img src="https://img.shields.io/badge/Windows-10%20e%2011-2F9BF0?style=for-the-badge&logo=windows&logoColor=white" alt="Windows 10 e 11" />
    <img src="https://img.shields.io/badge/ESP32--S3-SuperMini-E7352C?style=for-the-badge&logo=espressif&logoColor=white" alt="ESP32-S3 SuperMini" />
    <img src="https://img.shields.io/badge/Java-sem%20bibliotecas-ED8B00?style=for-the-badge&logo=openjdk&logoColor=white" alt="Java, sem bibliotecas externas" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-free%20to%20use%2C%20closed-2EE6A6?style=for-the-badge" alt="Uso grátis, código fechado" /></a>
  </p>

  <p>
    <a href="https://github.com/MorfyLabs/EnergyFlow/releases/latest/download/Nobreak.apk"><img src="./.github/assets/baixar-android.svg" alt="Baixar para Android" width="240" /></a>
    &nbsp;
    <a href="https://github.com/MorfyLabs/EnergyFlow/releases/latest/download/EnergyFlow-Setup.exe"><img src="./.github/assets/baixar-windows.svg" alt="Baixar para Windows" width="240" /></a>
    &nbsp;
    <a href="https://github.com/MorfyLabs/EnergyFlow/releases"><img src="./.github/assets/todas-as-versoes.svg" alt="Ver todas as versões" width="240" /></a>
  </p>
</div>

---

## O que faz

- **Ao vivo:** porcentagem, tensão do pack e por célula, autonomia estimada e se está na tomada ou na bateria.
- **Gráficos:** com zoom, resumo por período e exportação em planilha (CSV); no computador, também relatório em **PDF**.
- **Eventos:** faltas e voltas de energia, bateria carregada ou baixa e perda de sinal.
- **Alertas** no celular e no computador, inclusive com a janela fechada.
- **Aparência:** 11 mascotes animados, tema claro, escuro ou automático. No computador, cada um tem um efeito especial só dele.
- **Demonstração:** em Ajustes, *Emular dados* (no computador, *Dados de exemplo*) mostra o app funcionando sem o ESP32.

## Os mascotes

<p align="center">
  <img src="./.github/assets/mascotes.webp" alt="Bolha, Quadradinho, Pilha, Gatinho, Coração, Nuvem, Fantasminha, Cafezinho, Robozinho, Planeta e Lâmpada" width="80%" />
</p>

## Instalar

### No celular

1. No celular (Android 7.0 ou mais novo), baixe o [Nobreak.apk](https://github.com/MorfyLabs/EnergyFlow/releases/latest/download/Nobreak.apk).
2. Abra o arquivo e permita a instalação quando o Android perguntar.
3. Com o celular no Wi-Fi do roteador, abra o app: ele acha o ESP32 sozinho.

> **Vindo da versão 9.1 ou anterior?** A assinatura mudou: desinstale o app antigo antes. O histórico guardado no celular é apagado, e o app baixa de novo o que o ESP32 guardou.

### No computador (Windows 10 ou 11)

1. Baixe o [EnergyFlow-Setup.exe](https://github.com/MorfyLabs/EnergyFlow/releases/latest/download/EnergyFlow-Setup.exe) e instale (não pede administrador).
2. Se o Windows SmartScreen avisar, clique em *Mais informações* → *Executar assim mesmo*: o instalador ainda não tem assinatura digital.
3. Com o computador na mesma rede do ESP32, abra o app: ele acha o nobreak sozinho.

## Mascote solto na área de trabalho

Só no Windows, em **Ajustes → Mascote na área de trabalho**. Ele flutua pela tela, você arrasta para onde quiser, muda o tamanho pela barra ou pela roda do mouse e clica para ver o efeito especial. Fica só na área de trabalho ou por cima dos programas, pode ficar parado ou seguir o mouse, e se esconde quando há jogo (ou vídeo) em tela cheia.

| Mascote | Efeito especial |
|---|---|
| Bolha | solta bolhas que estouram |
| Quadradinho | dá um salto mortal com confete |
| Pilha | solta raios elétricos |
| Gatinho | pesca peixinhos e mia |
| Coração | explode em corações |
| Nuvem | abre um arco-íris |
| Fantasminha | some e faz buu! |
| Cafezinho | faz um coração de vapor |
| Robozinho | escaneia e conta em binário |
| Planeta | lança um foguete |
| Lâmpada | tem uma ideia brilhante |

## Atualizar

No computador, em **Ajustes → Sobre → Procurar atualização**.

No app, em **Ajustes → Atualização do app → Procurar atualização**. O app baixa a versão nova, confere o arquivo e abre o instalador do Android.

## Alertas

Em **Ajustes → Notificações**, ligue *Alertas em segundo plano*, permita as notificações e desative a economia de bateria do celular para o app. O botão **Testar notificação** mostra se o celular está deixando os alertas aparecerem. Com *Emular dados* ligado, os alertas reais ficam pausados.

## Montar o ESP32

A ligação do sensor e a gravação do firmware estão no [LEIA-ME.txt](./LEIA-ME.txt). Antes de gravar, preencha `WIFI_NOME`, `WIFI_SENHA` e `OTA_SENHA` no topo do `.ino`, e não envie suas senhas para o repositório.

## Desenvolvimento

| Pasta | Conteúdo |
|---|---|
| `nobreak_esp32/` | firmware (Arduino IDE), com atualização pelo Wi-Fi e histórico gravado no ESP32 |
| `app/` | app Android em Java |
| `pc/` | programa para Windows em Python (PySide6); o instalador é gerado pelo GitHub Actions |

`app/build.sh "o que mudou"` compila, assina e gera `app/saida/Nobreak.apk` e `app/saida/atualizacao.json`. A chave de assinatura fica **fora** do repositório (veja as variáveis no topo do script).

Para publicar uma versão: aumente `versionCode` e `versionName` no `AndroidManifest.xml` (e `__version__` em `pc/energyflow/__init__.py`), gere os arquivos e anexe a uma release nova `Nobreak.apk`, `atualizacao.json`, `EnergyFlow-Setup.exe` e `atualizacao-pc.json`. Os links e os apps usam sempre a última release, então ela precisa ter os quatro.

<p align="center">
  <sub>EnergyFlow · seu nobreak, sempre à vista.</sub>
</p>

## Licença

Uso gratuito, código fechado: veja [LICENSE](LICENSE). © 2026 MorfyLabs.
