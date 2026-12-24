//! Estado do nobreak: leitura atual, histórico, eventos e textos (Nucleo.java + Status.java).

use serde::{Deserialize, Serialize};

use super::banco::Banco;
use super::demo;
use super::detector::{self, Detector, CARREGANDO, DESCARREGANDO, INDEFINIDO};
use super::eventos::{self, Evento};
use super::rede::Leitura;

/// Os ajustes (mesmas chaves do `config.json` da versão anterior).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub ip: String,
    pub mah: i64,
    pub watts: i64,
    pub limite: i32,
    pub av_energia: bool,
    pub av_cheia: bool,
    pub av_baixa: bool,
    pub av_sinal: bool,
    pub tema: u8,
    pub modelo: usize,
    pub bandeja: bool,
    pub alertas: bool,
    pub aviso_proprio: bool,
    pub pet: bool,
    pub pet_por_cima: bool,
    pub pet_raio: i32,
    pub pet_parado: bool,
    pub pet_seguir: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pet_x: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pet_y: Option<i64>,
    #[serde(rename = "quedaDesde")]
    pub queda_desde: i64,
    #[serde(rename = "vistoEm")]
    pub visto_em: i64,
    #[serde(rename = "espAte")]
    pub esp_ate: i64,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs { ip: String::new(), mah: 2500, watts: 8, limite: 20, av_energia: true, av_cheia: true,
            av_baixa: true, av_sinal: true, tema: 1, modelo: 0, bandeja: true, alertas: true,
            aviso_proprio: true, pet: false, pet_por_cima: true, pet_raio: 60, pet_parado: false,
            pet_seguir: false, pet_x: None, pet_y: None, queda_desde: 0, visto_em: 0, esp_ate: 0 }
    }
}

impl Prefs {
    /// Lê o `config.json`; um campo estragado não apaga os outros.
    pub fn de_json(texto: &str) -> Prefs {
        let mut atual = Prefs::default();
        let Ok(serde_json::Value::Object(dados)) = serde_json::from_str(texto) else { return atual };
        for (chave, valor) in dados {
            let Ok(serde_json::Value::Object(mut tudo)) = serde_json::to_value(&atual) else { break };
            tudo.insert(chave, valor);
            if let Ok(novo) = serde_json::from_value(serde_json::Value::Object(tudo)) {
                atual = novo;
            }
        }
        atual
    }
}

pub struct Estado {
    pub banco: Banco,
    pub prefs: Prefs,
    pub conectado: bool,
    pub volts: f64,
    pub porcento: i32,
    pub uptime: i64,
    pub modo: i8,
    pub cheia: bool,
    pub versao: u64, // muda quando entra evento ou histórico novo
    pub demo: bool,
    /// Eventos novos ainda não avisados.
    pub avisos: Vec<u8>,
    detector: Detector,
    falhas: u32,
    resposta: f64, // relógio monotônico, em segundos
    tentou: f64,
    minuto: i64,
    buraco: i64, // última leitura antes de um tempo sem o computador acompanhar
    soma: Vec<i64>,
    gravado: f64,
    ultimo_modo: i8,
    era_cheia: Option<bool>,
    em_queda: bool,
    avisou_baixa: bool,
    sem_sinal: bool,
    baixa_desde: Option<f64>,
    ultima_boa: Option<f64>,
}

impl Estado {
    /// `agora` em segundos desde 1970; `relogio` é um relógio monotônico em segundos.
    pub fn novo(banco: Banco, prefs: Prefs, agora: i64, relogio: f64) -> Estado {
        let em_queda = prefs.queda_desde > 0 && agora - prefs.visto_em < 180;
        Estado { banco, prefs, conectado: false, volts: 0.0, porcento: 0, uptime: 0, modo: INDEFINIDO,
            cheia: false, versao: 0, demo: false, avisos: Vec::new(), detector: Detector::default(),
            falhas: 0, resposta: relogio, tentou: relogio, minuto: -1, buraco: 0, soma: Vec::new(),
            gravado: -100.0, ultimo_modo: INDEFINIDO, era_cheia: None, em_queda, avisou_baixa: false,
            sem_sinal: false, baixa_desde: None, ultima_boa: None }
    }

    pub fn precisa_procurar(&self) -> bool {
        self.prefs.ip.is_empty() || self.falhas >= 2
    }

    pub fn na_bateria(&self) -> bool {
        if self.demo { self.modo == DESCARREGANDO } else { self.em_queda }
    }

    /// Uma resposta do ESP32 (ou `None` se ele não respondeu).
    pub fn aplicar(&mut self, dados: Option<Leitura>, agora: i64, relogio: f64) {
        if self.demo {
            return;
        }
        if relogio - self.tentou > 60.0 {
            self.resposta = relogio; // o PC dormiu (ou o app parou): os 90 s começam de novo
        }
        self.tentou = relogio;
        self.conectado = dados.is_some();
        let Some(d) = dados else {
            self.falhas += 1;
            if !self.sem_sinal && !self.prefs.ip.is_empty() && relogio - self.resposta > 90.0 {
                self.sem_sinal = true;
                self.registrar(eventos::SEM_SINAL, agora);
            }
            return;
        };
        self.falhas = 0;
        self.resposta = relogio;
        self.volts = d.tensao;
        self.uptime = d.uptime;
        self.detector.adicionar((relogio * 1000.0) as i64, self.volts);
        (self.modo, self.cheia) = (self.detector.modo, self.detector.cheia);
        self.porcento = detector::porcentagem(self.volts);
        self.acumular(self.mv(), agora, relogio);
        self.detectar(agora, relogio);
    }

    fn mv(&self) -> i64 {
        (self.volts * 1000.0 + 0.5) as i64
    }

    pub fn aplicar_demo(&mut self, segundos: f64) {
        (self.porcento, self.volts, self.modo, self.cheia) = demo::leitura(segundos);
        self.conectado = true;
        self.uptime = 3 * 86400 + 5 * 3600 + 17 * 60 + segundos as i64;
    }

    fn acumular(&mut self, mv: i64, agora: i64, relogio: f64) {
        let t = agora / 60 * 60;
        if t != self.minuto {
            self.salvar_minuto(agora, relogio);
            self.minuto = t;
            self.soma.clear();
        }
        self.soma.push(mv);
        if relogio - self.gravado >= 10.0 {
            self.salvar_minuto(agora, relogio);
        }
    }

    pub fn salvar_minuto(&mut self, agora: i64, relogio: f64) {
        let (Some(&menor), Some(&maior), false) = (self.soma.iter().min(), self.soma.iter().max(), self.demo) else {
            return;
        };
        let media = self.soma.iter().sum::<i64>() / self.soma.len() as i64;
        if let Err(e) = self.banco.gravar(self.minuto, media, menor, maior) {
            eprintln!("não gravou o histórico: {e}");
        }
        self.gravado = relogio;
        let visto = self.prefs.visto_em;
        if visto > 0 && agora - visto > 600 && self.buraco == 0 {
            self.buraco = visto;
        }
        self.prefs.visto_em = agora;
    }

    fn detectar(&mut self, agora: i64, relogio: f64) {
        let parado = self.ultima_boa.map_or(0.0, |u| relogio - u);
        if parado > 180.0 {
            // o que aconteceu no meio é desconhecido
            self.encerrar_queda();
            (self.ultimo_modo, self.era_cheia, self.baixa_desde) = (INDEFINIDO, None, None);
        }
        self.ultima_boa = Some(relogio);
        if self.sem_sinal {
            self.sem_sinal = false;
            self.registrar(eventos::SINAL, agora);
        }
        match eventos::transicao(self.em_queda, self.ultimo_modo, self.modo, self.cheia, parado > 60.0) {
            Some(eventos::QUEDA) => {
                self.em_queda = true;
                self.prefs.queda_desde = agora;
                self.registrar(eventos::QUEDA, agora);
            }
            Some(tipo) => {
                self.encerrar_queda();
                self.registrar(tipo, agora);
            }
            None => {}
        }
        self.ultimo_modo = self.modo;
        if self.cheia && self.era_cheia == Some(false) && self.modo == CARREGANDO {
            self.registrar(eventos::CHEIA, agora);
        }
        self.era_cheia = Some(self.cheia);

        let limite = self.prefs.limite;
        if self.porcento > limite {
            self.baixa_desde = None;
        } else if self.baixa_desde.is_none() {
            self.baixa_desde = Some(relogio);
        }
        // Só conta se continuar baixa por 20 s: uma leitura isolada não vale
        if self.baixa_desde.is_some_and(|d| relogio - d >= 20.0) && !self.avisou_baixa {
            self.avisou_baixa = true;
            self.registrar(eventos::BAIXA, agora);
        } else if self.porcento > limite + 5 {
            self.avisou_baixa = false;
        }
    }

    fn encerrar_queda(&mut self) {
        self.em_queda = false;
        self.prefs.queda_desde = 0;
    }

    fn registrar(&mut self, tipo: u8, agora: i64) {
        if let Err(e) = self.banco.evento(Evento { t: agora, tipo, mv: self.mv() }) {
            eprintln!("não gravou o evento: {e}");
        }
        self.versao += 1;
        self.avisos.push(tipo);
    }

    /// Histórico do ESP32; devolve quantas linhas eram novas.
    pub fn importar(&mut self, linhas: &[(i64, i64, i64, i64)]) -> rusqlite::Result<usize> {
        let Some(ultima) = linhas.iter().map(|l| l.0).max() else { return Ok(0) };
        let mut novas = self.banco.importar(linhas)?;
        if self.buraco != 0 {
            let desde = std::mem::take(&mut self.buraco);
            let antigos = self.banco.eventos_desde(desde - 3600)?;
            for e in eventos::reconstruir(linhas, desde + 300, &antigos) {
                self.banco.evento(e)?;
                novas += 1;
            }
        }
        self.prefs.esp_ate = self.prefs.esp_ate.max(ultima);
        if novas > 0 {
            self.versao += 1;
        }
        Ok(novas)
    }

    // ------------------------------------------------------------ textos

    pub fn nome(&self) -> &'static str {
        if !self.conectado {
            "Sem leitura"
        } else if self.cheia {
            "Carregada"
        } else if self.modo == CARREGANDO {
            "Carregando"
        } else if self.porcento <= 5 {
            "Bateria crítica"
        } else if self.porcento <= self.prefs.limite {
            "Bateria baixa"
        } else if self.modo == DESCARREGANDO {
            "Na bateria"
        } else {
            "Estável"
        }
    }

    pub fn explicacao(&self) -> &'static str {
        if !self.conectado {
            "Aguardando o ESP32"
        } else if self.cheia {
            "Carga completa (estimativa)"
        } else if self.modo == CARREGANDO {
            "A tensão subiu e se manteve: provavelmente na tomada"
        } else if self.modo == DESCARREGANDO {
            "A tensão caiu e se manteve: possível falta de energia"
        } else {
            "Sem carga nem consumo perceptível"
        }
    }

    pub fn fluxo(&self) -> i8 {
        if !self.conectado || self.cheia { 0 } else { self.modo }
    }

    pub fn energia(&self) -> &'static str {
        match (self.conectado, self.modo) {
            (false, _) => "--",
            (_, CARREGANDO) => "Tomada",
            (_, DESCARREGANDO) => "Bateria",
            _ => "Estável",
        }
    }

    pub fn nivel(&self) -> &'static str {
        let p = self.porcento;
        if !self.conectado {
            "--"
        } else if p > 75 {
            "Cheia"
        } else if p > 45 {
            "Boa"
        } else if p > self.prefs.limite {
            "Média"
        } else {
            "Baixa"
        }
    }

    pub fn autonomia_minutos(&self) -> i64 {
        let ah = self.prefs.mah as f64 / 1000.0;
        let horas = ah * 11.1 * (self.porcento as f64 / 100.0) * 0.85 / self.prefs.watts.max(1) as f64;
        (horas * 60.0 + 0.5) as i64
    }
}

pub fn duracao(segundos: i64) -> String {
    let minutos = segundos / 60;
    if minutos < 1 {
        format!("{segundos} s")
    } else if minutos < 60 {
        format!("{minutos} min")
    } else {
        format!("{} h {} min", minutos / 60, minutos % 60)
    }
}
