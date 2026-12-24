// Monitor de nobreak 3S (Li-ion) - ESP32-S3 SuperMini
// Sensor de tensao (modulo 0-25V) no GPIO1.
//
// Arduino IDE: placa "ESP32S3 Dev Module", "USB CDC On Boot: Enabled".
// "Partition Scheme": deixe o padrao (tem espaco para OTA e para o historico).

// ============ SEU WI-FI (o do roteador, 2,4 GHz) ============
const char* WIFI_NOME  = "NOME_DA_REDE";
const char* WIFI_SENHA = "SENHA_DA_REDE";
const char* OTA_SENHA  = "TROQUE_ESTA_SENHA";  // pedida ao enviar codigo pelo Wi-Fi
// ============================================================

#include <WiFi.h>
#include <esp_wifi.h>
#include <esp_timer.h>
#include <WiFiUdp.h>
#include <WebServer.h>
#include <Preferences.h>
#include <ArduinoOTA.h>
#include <LittleFS.h>
#include <sys/time.h>
#include <time.h>

// Um registro do historico: hora e tensao do pack em milivolts
struct Registro {
  uint32_t t;
  uint16_t media, minima, maxima;
};

const int PINO_SENSOR = 1;            // GPIO1
const float FATOR_PADRAO = 5.0f;      // modulo 30k/7,5k
const uint16_t PORTA_BUSCA = 4210;    // o app procura o ESP nesta porta

const uint32_t INTERVALO = 300;       // um registro a cada 5 minutos
const size_t POR_ARQUIVO = 8640;      // 30 dias por arquivo: guarda de 30 a 60 dias
const int NA_MEMORIA = 2016;          // 7 dias na RAM, se a memoria flash falhar
const int POR_RESPOSTA = 500;         // o app baixa em partes deste tamanho
const uint32_t HORA_VALIDA = 1700000000UL;

WebServer server(80);
WiFiUDP udp;
Preferences prefs;

float fator = FATOR_PADRAO;
float tensao = 0;                     // tensao do pack, filtrada
unsigned long ultimaLeitura = 0;
unsigned long ultimaTentativa = 0;
bool otaPronto = false;

Registro memoria[NA_MEMORIA];         // esperando a hora certa (ou sem flash)
int naMemoria = 0;
bool temArquivos = false;
uint32_t somaHist = 0, contaHist = 0, inicioHist = 0;
uint16_t minHist = 65535, maxHist = 0;

// Media de varias amostras, em volts no pino
float lerPino() {
  uint32_t soma = 0;
  for (int i = 0; i < 64; i++) soma += analogReadMilliVolts(PINO_SENSOR);
  return soma / 64.0f / 1000.0f;
}

// Curva aproximada de uma celula Li-ion (18650). 12,41 V no pack = 100%
int porcentagem(float pack) {
  const float v[] = {3.30, 3.50, 3.60, 3.70, 3.80, 3.90, 4.00, 4.10, 12.41f / 3.0f};
  const int   p[] = {   0,    6,   12,   25,   45,   65,   80,   90,  100};
  float c = pack / 3.0f;
  if (c <= v[0]) return 0;
  for (int i = 1; i < 9; i++) {
    if (c <= v[i]) return p[i - 1] + (p[i] - p[i - 1]) * (c - v[i - 1]) / (v[i] - v[i - 1]) + 0.5f;
  }
  return 100;
}

// ---------------------------------------------------------------- historico

uint32_t segundosLigado() {
  return (uint32_t)(esp_timer_get_time() / 1000000ULL);
}

bool horaCerta() {
  return (uint32_t)time(nullptr) > HORA_VALIDA;
}

void gravarArquivo(const Registro &r) {
  if (LittleFS.exists("/hist.bin")) {
    File atual = LittleFS.open("/hist.bin", FILE_READ);
    size_t tamanho = atual ? atual.size() : 0;
    atual.close();
    if (tamanho >= POR_ARQUIVO * sizeof(Registro)) {
      LittleFS.remove("/antigo.bin");
      LittleFS.rename("/hist.bin", "/antigo.bin");
    }
  }
  File f = LittleFS.open("/hist.bin", FILE_APPEND);
  if (!f) return;
  f.write((const uint8_t*)&r, sizeof(r));
  f.close();
}

// Data os registros feitos antes de saber a hora e grava na flash
void guardarPendentes() {
  if (!horaCerta()) return;
  uint32_t agora = time(nullptr), ligado = segundosLigado();
  int restam = 0;
  for (int i = 0; i < naMemoria; i++) {
    Registro r = memoria[i];
    if (r.t < HORA_VALIDA) r.t = agora - (ligado - r.t);  // estava em "segundos ligado"
    if (temArquivos) gravarArquivo(r);
    else memoria[restam++] = r;
  }
  naMemoria = restam;
}

// Chamada a cada leitura; fecha um registro a cada 5 minutos
void acumular() {
  uint32_t ligado = segundosLigado();
  uint16_t mv = (uint16_t)constrain(tensao * 1000.0f, 0.0f, 65000.0f);
  if (contaHist == 0) inicioHist = ligado;
  somaHist += mv;
  contaHist++;
  if (mv < minHist) minHist = mv;
  if (mv > maxHist) maxHist = mv;
  if (ligado - inicioHist < INTERVALO) return;

  Registro r;
  r.t = horaCerta() ? (uint32_t)time(nullptr) - (ligado - inicioHist) : inicioHist;
  r.media = somaHist / contaHist;
  r.minima = minHist;
  r.maxima = maxHist;
  if (naMemoria == NA_MEMORIA) {  // cheia: descarta o mais antigo
    memmove(memoria, memoria + 1, sizeof(Registro) * (NA_MEMORIA - 1));
    naMemoria--;
  }
  memoria[naMemoria++] = r;
  guardarPendentes();
  somaHist = 0;
  contaHist = 0;
  minHist = 65535;
  maxHist = 0;
}

void acrescentar(const Registro &r, uint32_t desde, String &saida, int &quantos) {
  if (quantos >= POR_RESPOSTA || r.t <= desde || r.t < HORA_VALIDA) return;
  char linha[48];
  snprintf(linha, sizeof(linha), "%lu,%u,%u,%u\n", (unsigned long)r.t,
           (unsigned)r.media, (unsigned)r.minima, (unsigned)r.maxima);
  saida += linha;
  quantos++;
}

void listarArquivo(const char* nome, uint32_t desde, String &saida, int &quantos) {
  if (quantos >= POR_RESPOSTA || !LittleFS.exists(nome)) return;
  File f = LittleFS.open(nome, FILE_READ);
  if (!f) return;
  // Os registros estao em ordem: busca o primeiro depois de "desde"
  size_t ini = 0, fim = f.size() / sizeof(Registro);
  Registro r;
  while (ini < fim) {
    size_t meio = (ini + fim) / 2;
    f.seek(meio * sizeof(Registro));
    f.read((uint8_t*)&r, sizeof(r));
    if (r.t <= desde) ini = meio + 1;
    else fim = meio;
  }
  f.seek(ini * sizeof(Registro));
  while (quantos < POR_RESPOSTA && f.read((uint8_t*)&r, sizeof(r)) == sizeof(r)) {
    acrescentar(r, desde, saida, quantos);
  }
  f.close();
}

// O app pede: /historico?desde=HORA&agora=HORA
// Resposta: uma linha por registro "hora,media,minima,maxima" (mV)
void responderHistorico() {
  uint32_t desde = strtoul(server.arg("desde").c_str(), nullptr, 10);
  uint32_t agora = strtoul(server.arg("agora").c_str(), nullptr, 10);
  if (!horaCerta() && agora > HORA_VALIDA) {  // sem internet: usa a hora do celular
    struct timeval tv = {(time_t)agora, 0};
    settimeofday(&tv, nullptr);
  }
  guardarPendentes();

  String saida;
  saida.reserve(16000);
  int quantos = 0;
  if (temArquivos) {
    listarArquivo("/antigo.bin", desde, saida, quantos);
    listarArquivo("/hist.bin", desde, saida, quantos);
  } else {
    for (int i = 0; i < naMemoria; i++) acrescentar(memoria[i], desde, saida, quantos);
  }
  server.send(200, "text/csv", saida);
}

// ---------------------------------------------------------------- rede

// Dados para o aplicativo
void responderApi() {
  char json[160];
  snprintf(json, sizeof(json),
           "{\"tensao\":%.2f,\"celula\":%.2f,\"porcentagem\":%d,\"pino\":%.3f,\"uptime\":%lu}",
           tensao, tensao / 3.0f, porcentagem(tensao), lerPino(), (unsigned long)segundosLigado());
  server.send(200, "application/json", json);
}

// Pagina simples para testar pelo navegador
void responderPagina() {
  String h = "Nobreak: " + String(tensao, 2) + " V (" + String(porcentagem(tensao)) + "%)";
  server.send(200, "text/plain", h);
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

  temArquivos = LittleFS.begin(true);  // formata na primeira vez
  if (!temArquivos) Serial.println("Sem memoria para arquivos: historico so na RAM");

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
  server.on("/historico", responderHistorico);
  server.begin();
  udp.begin(PORTA_BUSCA);
}

void loop() {
  server.handleClient();
  atenderBusca();
  cuidarWifi();

  // Na primeira conexao: liga a atualizacao pelo Wi-Fi e busca a hora na internet
  if (!otaPronto && WiFi.status() == WL_CONNECTED) {
    ArduinoOTA.begin();
    configTime(0, 0, "pool.ntp.org", "time.google.com");
    otaPronto = true;
  }
  if (otaPronto) ArduinoOTA.handle();

  if (millis() - ultimaLeitura >= 1000) {
    ultimaLeitura = millis();
    tensao = tensao * 0.8f + lerPino() * fator * 0.2f;
    acumular();
    if (WiFi.status() == WL_CONNECTED) {
      Serial.printf("%.2f V  %d%%  IP %s\n", tensao, porcentagem(tensao),
                    WiFi.localIP().toString().c_str());
    } else {
      Serial.printf("%.2f V  Sem Wi-Fi: confira nome, senha e se a rede e 2,4 GHz\n", tensao);
    }
  }
  delay(2);
}
