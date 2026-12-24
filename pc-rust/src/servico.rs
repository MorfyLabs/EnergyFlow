//! O que demora (rede e atualização) roda fora da janela e conversa por mensagens.

use std::net::Ipv4Addr;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::nucleo::{atualiza, rede};

pub enum Msg {
    /// Resposta do ESP32 (ou `None`) e o IP usado.
    Leitura(Option<rede::Leitura>, String),
    Achou(String),
    NaoAchou,
    Historico(Vec<(i64, i64, i64, i64)>),
}

/// O que a janela conta para a thread da rede.
#[derive(Default)]
pub struct Pedidos {
    pub ip: String,
    pub precisa_procurar: bool,
    pub visivel: bool,
    pub pausada: bool,
    pub procurar_ja: bool,
    pub esp_ate: i64,
    pub placas: Vec<(Ipv4Addr, Option<Ipv4Addr>)>,
}

pub struct Rede {
    pub pedidos: Arc<Mutex<Pedidos>>,
    acordar: Sender<()>,
    pub recebidas: Receiver<Msg>,
}

impl Rede {
    pub fn comecar(inicial: Pedidos) -> Rede {
        let pedidos = Arc::new(Mutex::new(inicial));
        let (acordar, acordou) = channel::<()>();
        let (manda, recebidas) = channel();
        let dela = pedidos.clone();
        thread::spawn(move || {
            let (mut procurou, mut historico_em) = (None, None);
            loop {
                // um erro inesperado não pode parar o monitoramento
                let _ = catch_unwind(AssertUnwindSafe(|| volta(&dela, &manda, &mut procurou, &mut historico_em)));
                match acordou.recv_timeout(Duration::from_secs(2)) {
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    _ => while acordou.try_recv().is_ok() {},
                }
            }
        });
        Rede { pedidos, acordar, recebidas }
    }

    pub fn acordar(&self) {
        let _ = self.acordar.send(());
    }
}

fn travar<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn volta(pedidos: &Mutex<Pedidos>, manda: &Sender<Msg>, procurou: &mut Option<Instant>,
    historico_em: &mut Option<Instant>) {
    let (pausada, visivel, procurar_ja, precisa, placas) = {
        let mut p = travar(pedidos);
        (p.pausada, p.visivel, std::mem::take(&mut p.procurar_ja), p.precisa_procurar, p.placas.clone())
    };
    if pausada {
        return;
    }
    let espera = Duration::from_secs(if visivel { 10 } else { 60 });
    if procurar_ja || (precisa && procurou.is_none_or(|q| q.elapsed() >= espera)) {
        *procurou = Some(Instant::now());
        match rede::procurar(&placas, Duration::from_millis(1500), rede::PORTA) {
            Some(ip) => {
                travar(pedidos).ip = ip.clone();
                let _ = manda.send(Msg::Achou(ip));
            }
            None if procurar_ja => {
                let _ = manda.send(Msg::NaoAchou);
            }
            None => {}
        }
    }
    let (ip, desde) = {
        let p = travar(pedidos);
        (p.ip.clone(), p.esp_ate)
    };
    if ip.is_empty() {
        return;
    }
    let resposta = rede::ler(&ip);
    let respondeu = resposta.is_some();
    let _ = manda.send(Msg::Leitura(resposta, ip.clone()));
    if respondeu && historico_em.is_none_or(|h| h.elapsed() >= Duration::from_secs(300)) {
        *historico_em = Some(Instant::now());
        // firmware antigo não tem histórico
        if let Ok(linhas) = rede::historico(&ip, desde, chrono::Utc::now().timestamp()) {
            if !linhas.is_empty() {
                let _ = manda.send(Msg::Historico(linhas));
            }
        }
    }
}

/// O estado do botão de atualização, visto pela janela.
#[derive(Default)]
pub struct Situacao {
    pub texto: String,
    pub botao: String, // vazio = ocupado
    nova: Option<atualiza::Versao>,
    pub instalar: Option<PathBuf>,
    pub mudou: bool,
}

#[derive(Clone)]
pub struct Atualizador {
    pasta: PathBuf,
    pub situacao: Arc<Mutex<Situacao>>,
}

impl Atualizador {
    pub fn novo(pasta: PathBuf) -> Atualizador {
        let situacao = Situacao { botao: "Procurar atualização".into(), ..Situacao::default() };
        Atualizador { pasta, situacao: Arc::new(Mutex::new(situacao)) }
    }

    fn dizer(&self, texto: &str, botao: &str) {
        let mut s = travar(&self.situacao);
        (s.texto, s.botao, s.mudou) = (texto.into(), botao.into(), true);
    }

    pub fn ver<T>(&self, f: impl FnOnce(&mut Situacao) -> T) -> T {
        f(&mut travar(&self.situacao))
    }

    /// O clique no botão: procura ou, se já achou, baixa.
    pub fn agir(&self) {
        let (livre, nova) = self.ver(|s| (!s.botao.is_empty(), s.nova.clone()));
        if !livre {
            return;
        }
        self.dizer(if nova.is_some() { "Baixando…" } else { "Procurando…" }, "");
        let eu = self.clone();
        thread::spawn(move || match nova {
            None => match atualiza::procurar(env!("CARGO_PKG_VERSION")) {
                Ok(Some(v)) => {
                    let texto = format!("Versão {} disponível. {}", v.versao, v.notas);
                    eu.ver(|s| s.nova = Some(v));
                    eu.dizer(&texto, "Baixar e instalar");
                }
                Ok(None) => eu.dizer("Você está na versão mais recente.", "Procurar atualização"),
                Err(_) => eu.dizer("Não deu para procurar agora. Confira a internet.", "Procurar atualização"),
            },
            Some(v) => {
                let meio = eu.clone();
                match atualiza::baixar(&v, &eu.pasta, |pct| meio.dizer(&format!("Baixando… {pct}%"), "")) {
                    Ok(caminho) => {
                        eu.dizer("Instalando…", "");
                        eu.ver(|s| s.instalar = Some(caminho));
                    }
                    Err(e) => eu.dizer(&format!("Não deu para baixar: {e}"), "Baixar e instalar"),
                }
            }
        });
    }

    pub fn falhou_ao_abrir(&self) {
        self.dizer("Não deu para abrir o instalador.", "Baixar e instalar");
    }
}
