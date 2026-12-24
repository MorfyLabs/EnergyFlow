// Monitor de nobreak 3S (Li-ion) - ESP32-S3 SuperMini
// Sensor de tensao (modulo 0-25V) no GPIO1.
//
// Arduino IDE: placa "ESP32S3 Dev Module", "USB CDC On Boot: Enabled".

// ============ SEU WI-FI (o do roteador, 2,4 GHz) ============
const char* WIFI_NOME  = "NOME_DA_REDE";
const char* WIFI_SENHA = "SENHA_DA_REDE";
const char* OTA_SENHA  = "TROQUE_ESTA_SENHA";  // pedida ao enviar codigo pelo Wi-Fi
// ============================================================

#include <WiFi.h>
#include <esp_wifi.h>
#include <WiFiUdp.h>
#include <WebServer.h>
#include <Preferences.h>
#include <ArduinoOTA.h>

const int PINO_SENSOR = 1;            // GPIO1
const float FATOR_PADRAO = 5.0f;      // modulo 30k/7,5k
const uint16_t PORTA_BUSCA = 4210;    // o app procura o ESP nesta porta

WebServer server(80);
WiFiUDP udp;
Preferences prefs;

float fator = FATOR_PADRAO;
float tensao = 0;                     // tensao do pack, filtrada
unsigned long ultimaLeitura = 0;
unsigned long ultimaTentativa = 0;
bool otaPronto = false;

// Media de varias amostras, em volts no pino
float lerPino() {
  uint32_t soma = 0;
  for (int i = 0; i < 64; i++) soma += analogReadMilliVolts(PINO_SENSOR);
  return soma / 64.0f / 1000.0f;
}

// Curva aproximada de uma celula Li-ion (18650)
int porcentagem(float pack) {
  const float v[] = {3.30, 3.50, 3.60, 3.70, 3.80, 3.90, 4.00, 4.10, 4.20};
  const int   p[] = {   0,    6,   12,   25,   45,   65,   80,   90,  100};
  float c = pack / 3.0f;
  if (c <= v[0]) return 0;
  for (int i = 1; i < 9; i++) {
    if (c <= v[i]) return p[i - 1] + (p[i] - p[i - 1]) * (c - v[i - 1]) / (v[i] - v[i - 1]) + 0.5f;
  }
  return 100;
}

// Dados para o aplicativo
void responderApi() {
  char json[160];
  snprintf(json, sizeof(json),
           "{\"tensao\":%.2f,\"celula\":%.2f,\"porcentagem\":%d,\"pino\":%.3f,\"uptime\":%lu}",
           tensao, tensao / 3.0f, porcentagem(tensao), lerPino(), millis() / 1000UL);
  server.send(200, "application/json", json);
}

// Pagina simples para testar pelo navegador
void responderPagina() {
  String h = "Nobreak: " + String(tensao, 2) + " V (" + String(porcentagem(tensao)) + "%)";
  server.send(200, "text/plain", h);
}

// Calibracao: recebe a tensao real do pack medida com multimetro
void calibrar() {
  float real = server.arg("v").toFloat();
  float pino = lerPino();
  float novo = pino > 0.5f ? real / pino : 0;
  if (real < 6 || real > 14 || novo < 4.0f || novo > 6.5f) {
    server.send(400, "text/plain", "Valor fora do esperado.");
    return;
  }
  fator = novo;
  prefs.putFloat("fator", fator);
  tensao = pino * fator;
  server.send(200, "text/plain", "Calibrado");
}

// Responde quando o aplicativo procura o ESP na rede
void atenderBusca() {
  if (udp.parsePacket() <= 0) return;
  char buf[16] = {0};
  udp.read(buf, sizeof(buf) - 1);
  if (strcmp(buf, "NOBREAK?") != 0) return;
  udp.beginPacket(udp.remoteIP(), udp.remotePort());
  udp.print("NOBREAK!");
  udp.endPacket();
}

// Procura a rede e conecta. Aceita nomes parecidos (ex.: MINHA_REDE_2G)
void conectarWifi() {
  WiFi.disconnect();
  delay(100);

  String procurado = WIFI_NOME;
  procurado.toLowerCase();
  if (procurado.endsWith(".")) procurado.remove(procurado.length() - 1);

  String escolhida = "";
  int melhorSinal = -1000;
  bool exata = false;

  int total = WiFi.scanNetworks();
  Serial.printf("\nRedes 2,4 GHz encontradas: %d\n", total);
  for (int i = 0; i < total; i++) {
    String nome = WiFi.SSID(i);
    Serial.printf("  \"%s\"  sinal %d  canal %d\n", nome.c_str(), (int)WiFi.RSSI(i), (int)WiFi.channel(i));
    String minusculo = nome;
    minusculo.toLowerCase();
    bool igual = nome == WIFI_NOME;
    if (!igual && minusculo.indexOf(procurado) < 0) continue;
    // Nome identico vence; entre os parecidos, o de sinal mais forte
    if ((igual && !exata) || (igual == exata && WiFi.RSSI(i) > melhorSinal)) {
      escolhida = nome;
      melhorSinal = WiFi.RSSI(i);
      exata = igual;
    }
  }
  WiFi.scanDelete();

  // Nao apareceu na busca (rede oculta, por exemplo): tenta assim mesmo
  if (escolhida.length() == 0) escolhida = WIFI_NOME;

  Serial.printf("Conectando em \"%s\"...\n", escolhida.c_str());
  WiFi.begin(escolhida.c_str(), WIFI_SENHA);

  // Algumas placas SuperMini so conectam com menos potencia: alterna a cada tentativa
  static bool potenciaBaixa = false;
  WiFi.setTxPower(potenciaBaixa ? WIFI_POWER_8_5dBm : WIFI_POWER_19_5dBm);
  potenciaBaixa = !potenciaBaixa;
}

// Se o Wi-Fi cair (ou o roteador demorar a ligar), tenta de novo a cada 30 s
void cuidarWifi() {
  if (WiFi.status() == WL_CONNECTED) return;
  if (millis() - ultimaTentativa < 30000) return;
  conectarWifi();
  ultimaTentativa = millis();
}

void setup() {
  Serial.begin(115200);
#if ARDUINO_USB_CDC_ON_BOOT
  Serial.setTxTimeoutMs(0);  // sem cabo USB, o Serial nao pode travar o programa
#endif
  analogReadResolution(12);
  analogRead(PINO_SENSOR);  // inicia o pino antes de ajustar a atenuacao
  analogSetPinAttenuation(PINO_SENSOR, ADC_11db);

  prefs.begin("nobreak", false);
  fator = prefs.getFloat("fator", FATOR_PADRAO);
  tensao = lerPino() * fator;

  WiFi.setHostname("nobreak");
  WiFi.mode(WIFI_STA);
  WiFi.setSleep(false);     // responde mais rapido
  WiFi.setAutoReconnect(false);             // quem reconecta e o cuidarWifi()
  WiFi.setMinSecurity(WIFI_AUTH_WPA_PSK);   // aceita roteadores antigos

  wifi_country_t pais = {};                 // Brasil: canais 1 a 13
  memcpy(pais.cc, "BR", 3);
  pais.schan = 1;
  pais.nchan = 13;
  pais.policy = WIFI_COUNTRY_POLICY_MANUAL;
  esp_wifi_set_country(&pais);

  // Mostra no Monitor Serial por que a conexao falhou
  WiFi.onEvent([](arduino_event_id_t evento, arduino_event_info_t info) {
    int motivo = info.wifi_sta_disconnected.reason;
    if (motivo == 8) return;  // desconexao pedida pelo proprio codigo
    Serial.printf("Falha no Wi-Fi, motivo %d%s\n", motivo,
                  motivo == 201 ? " (rede nao encontrada)"
                  : (motivo == 15 || motivo == 202 || motivo == 204) ? " (confira a senha)" : "");
  }, ARDUINO_EVENT_WIFI_STA_DISCONNECTED);

  conectarWifi();
  ultimaTentativa = millis();

  ArduinoOTA.setHostname("nobreak");
  ArduinoOTA.setPassword(OTA_SENHA);

  server.on("/", responderPagina);
  server.on("/api", responderApi);
  server.on("/calibrar", HTTP_POST, calibrar);
  server.begin();
  udp.begin(PORTA_BUSCA);
}

void loop() {
  server.handleClient();
  atenderBusca();
  cuidarWifi();

  // Atualizacao pelo Wi-Fi: so liga depois da primeira conexao
  if (!otaPronto && WiFi.status() == WL_CONNECTED) {
    ArduinoOTA.begin();
    otaPronto = true;
  }
  if (otaPronto) ArduinoOTA.handle();

  if (millis() - ultimaLeitura >= 1000) {
    ultimaLeitura = millis();
    tensao = tensao * 0.8f + lerPino() * fator * 0.2f;
    if (WiFi.status() == WL_CONNECTED) {
      Serial.printf("%.2f V  %d%%  IP %s\n", tensao, porcentagem(tensao),
                    WiFi.localIP().toString().c_str());
    } else {
      Serial.printf("%.2f V  Sem Wi-Fi: confira nome, senha e se a rede e 2,4 GHz\n", tensao);
    }
  }
  delay(2);
}
