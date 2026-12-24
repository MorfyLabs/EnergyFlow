//! Dados emulados, para ver o app funcionando sem o ESP32 (Demo.java).

use super::banco::Banco;
use super::detector::{porcentagem, CARREGANDO, DESCARREGANDO, INDEFINIDO};
use super::eixo::{DIA, HORA};
use super::eventos::{Evento, CHEIA, QUEDA, VOLTOU};

/// Tensão do pack que corresponde a uma porcentagem.
pub fn tensao(pct: i32) -> f64 {
    if pct >= 100 {
        return 12.43;
    }
    let (mut baixo, mut alto) = (9.9, 12.41);
    for _ in 0..24 {
        let meio = (baixo + alto) / 2.0;
        if porcentagem(meio) < pct {
            baixo = meio;
        } else {
            alto = meio;
        }
    }
    alto
}

/// Volta de 60 s: carrega, fica cheia, acaba a energia, descarrega. (%, V, modo, cheia)
pub fn leitura(segundos: f64) -> (i32, f64, i8, bool) {
    let v = segundos as i64 % 60;
    let (pct, modo) = match v {
        0..22 => (40 + (v * 60 / 22) as i32, CARREGANDO),
        22..28 => (100, INDEFINIDO),
        _ => (100 - ((v - 28) * 92 / 31) as i32, DESCARREGANDO),
    };
    (pct, tensao(pct), modo, pct >= 100 && modo != DESCARREGANDO)
}

/// Sorteio simples e repetível.
struct Sorte(u64);

impl Sorte {
    fn ate(&mut self, n: u64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n) as i64
    }
}

/// Histórico de 35 dias com algumas quedas de energia.
pub fn preencher(banco: &mut Banco, agora: i64) -> rusqlite::Result<()> {
    banco.apagar_historico()?;
    banco.apagar_eventos()?;
    let mut sorte = Sorte(0x9E3779B97F4A7C15);
    let mut quedas = Vec::new();
    for dia in (0..35).rev() {
        if dia != 0 && dia != 1 && dia % 3 != 0 {
            continue;
        }
        let inicio = agora - dia * DIA - if dia == 0 { 3000 } else { sorte.ate(40000) };
        quedas.push((inicio, inicio + if dia == 0 { 1500 } else { 900 + sorte.ate(3600) }));
    }
    quedas.insert(quedas.len() - 1, (agora - 11 * HORA, agora - 11 * HORA + 4200));
    let mut t = (agora - 35 * DIA) / 60 * 60;
    let mut linhas = Vec::new();
    while t < agora - 60 {
        let mut pct = 100.0;
        for &(a, b) in &quedas {
            if a <= t && t < b {
                pct = 100.0 - (t - a) as f64 / 90.0;
            } else if b <= t && t < b + 5400 {
                let fim = 100.0 - (b - a) as f64 / 90.0;
                pct = fim + (100.0 - fim) * (t - b) as f64 / 5400.0;
            }
        }
        let mv = (tensao(pct as i32) * 1000.0).round() as i64 + sorte.ate(13) - 6;
        linhas.push((t, mv, mv - 8 - sorte.ate(8), mv + 8 + sorte.ate(8)));
        t += if t > agora - DIA { 60 } else { 300 };
    }
    banco.importar(&linhas)?;
    for &(a, b) in &quedas {
        banco.evento(Evento { t: a, tipo: QUEDA, mv: 12350 })?;
        let fundo = (tensao((100.0 - (b - a) as f64 / 90.0) as i32) * 1000.0).round() as i64;
        banco.evento(Evento { t: b, tipo: VOLTOU, mv: fundo })?;
        if b + 5400 < agora {
            banco.evento(Evento { t: b + 5400, tipo: CHEIA, mv: 12430 })?;
        }
    }
    Ok(())
}
