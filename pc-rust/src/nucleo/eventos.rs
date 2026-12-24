//! Eventos do nobreak e as contas em cima deles (mesma lógica do Evento.java).

use super::detector::{CARREGANDO, DESCARREGANDO, INDEFINIDO};

pub const QUEDA: u8 = 1;
pub const VOLTOU: u8 = 2;
pub const CHEIA: u8 = 3;
pub const BAIXA: u8 = 4;
pub const SEM_SINAL: u8 = 5;
pub const SINAL: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evento {
    pub t: i64, // segundos
    pub tipo: u8,
    pub mv: i64,
}

/// Diz, a cada leitura, se começou (QUEDA) ou terminou (VOLTOU) uma queda.
pub fn transicao(em_queda: bool, antes: i8, modo: i8, cheia: bool, lacuna: bool) -> Option<u8> {
    if !em_queda {
        return (modo != antes && modo == DESCARREGANDO).then_some(QUEDA);
    }
    if modo == CARREGANDO || cheia || (!lacuna && antes == DESCARREGANDO && modo == INDEFINIDO) {
        return Some(VOLTOU);
    }
    None
}

/// Intervalos (início, fim) na bateria.
pub fn na_bateria(em_ordem: &[Evento], agora: i64, ainda: bool) -> Vec<(i64, i64)> {
    let mut r = Vec::new();
    let (mut inicio, mut perdido, mut sem_contato) = (None, None, false);
    for e in em_ordem {
        match e.tipo {
            QUEDA => {
                if let (Some(i), Some(p)) = (inicio, perdido) {
                    r.push((i, p));
                }
                (inicio, perdido, sem_contato) = (Some(e.t), None, false);
            }
            VOLTOU => {
                if let Some(i) = inicio {
                    r.push((i, e.t));
                    (inicio, perdido) = (None, None);
                }
            }
            SEM_SINAL => {
                sem_contato = true;
                if inicio.is_some() {
                    perdido = Some(e.t);
                }
            }
            SINAL => sem_contato = false,
            _ => {}
        }
    }
    if let Some(i) = inicio {
        if ainda && !sem_contato {
            r.push((i, agora));
        } else if let Some(p) = perdido {
            r.push((i, p));
        }
    }
    r
}

pub fn somar(intervalos: &[(i64, i64)], de: i64, ate: i64) -> i64 {
    intervalos.iter().map(|&(i, f)| (ate.min(f) - de.max(i)).max(0)).sum()
}

pub fn quedas(eventos: &[Evento], de: i64, ate: i64) -> usize {
    eventos.iter().filter(|e| e.tipo == QUEDA && de <= e.t && e.t < ate).count()
}

/// Quedas que aconteceram com o computador desligado, vistas no histórico do ESP32.
/// `linhas` são (t, média, mínima, máxima) em ordem, uma a cada 5 minutos; `desde` é a
/// última vez que o app leu ao vivo. O horário é aproximado e uma queda curta pode escapar.
pub fn reconstruir(linhas: &[(i64, i64, i64, i64)], desde: i64, existentes: &[Evento]) -> Vec<Evento> {
    let mut novas = Vec::new();
    let mut antes: Vec<i64> = Vec::new(); // uma queda pode se dividir em duas médias
    let (mut fundo, mut anterior, mut caindo) = (0, 0, false);
    for &(t, med, _, _) in linhas {
        if anterior > 0 && t - anterior > 1200 {
            antes.clear(); // buraco no histórico: não dá para comparar
            caindo = false;
        }
        anterior = t;
        if !caindo {
            let nivel = antes.iter().copied().max().unwrap_or(med);
            if nivel - med >= 100 {
                (caindo, fundo) = (true, med);
                antes.clear();
                if t > desde {
                    novas.push(Evento { t, tipo: QUEDA, mv: nivel });
                }
            } else {
                antes.push(med);
                if antes.len() > 3 {
                    antes.remove(0);
                }
            }
        } else if med - fundo >= 100 {
            caindo = false;
            antes = vec![med];
            if t > desde {
                novas.push(Evento { t, tipo: VOLTOU, mv: fundo });
            }
        } else {
            fundo = fundo.min(med);
        }
    }
    novas.retain(|n| !existentes.iter().any(|e| e.tipo == n.tipo && (e.t - n.t).abs() <= 600));
    novas
}
