//! Acha o ESP32 na rede e conversa com ele, do mesmo jeito que o app do celular.

use std::io::{ErrorKind, Read};
use std::net::{Ipv4Addr, UdpSocket};
use std::time::{Duration, Instant};

pub const PORTA: u16 = 4210;
pub const PEDIDO: &[u8] = b"NOBREAK?";
pub const RESPOSTA: &[u8] = b"NOBREAK!";

/// Para onde perguntar numa placa de rede: o broadcast e cada endereço do /24.
pub fn alvos(ip: Ipv4Addr, broadcast: Option<Ipv4Addr>) -> Vec<Ipv4Addr> {
    let mut lista = vec![Ipv4Addr::BROADCAST];
    lista.extend(broadcast.filter(|b| *b != Ipv4Addr::BROADCAST));
    let [a, b, c, _] = ip.octets();
    lista.extend((1..255).map(|i| Ipv4Addr::new(a, b, c, i)).filter(|d| *d != ip));
    lista
}

/// IP do ESP32. `placas` = (ip do computador, broadcast) de cada placa ativa.
pub fn procurar(placas: &[(Ipv4Addr, Option<Ipv4Addr>)], espera: Duration, porta: u16) -> Option<String> {
    let mut abertos = Vec::new();
    for &(ip, broadcast) in placas {
        let Ok(s) = UdpSocket::bind((ip, 0)) else { continue };
        if s.set_broadcast(true).is_err() || s.set_nonblocking(true).is_err() {
            continue;
        }
        for destino in alvos(ip, broadcast) {
            let _ = s.send_to(PEDIDO, (destino, porta)); // um endereço que falha não para a busca
        }
        abertos.push(s);
    }
    let fim = Instant::now() + espera;
    let mut dados = [0u8; 32];
    while !abertos.is_empty() && Instant::now() < fim {
        for s in &abertos {
            // erro aqui é "nada ainda" ou o aviso de porta fechada do Windows
            if let Ok((n, origem)) = s.recv_from(&mut dados) {
                if &dados[..n] == RESPOSTA {
                    return Some(origem.ip().to_string());
                }
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

/// Busca um endereço do ESP32 (rede local: sem proxy, que o `ureq` não usa sozinho).
fn baixar(url: &str, espera: Duration) -> std::io::Result<String> {
    let r = ureq::get(url).timeout(espera).call().map_err(std::io::Error::other)?;
    let esperado: Option<u64> = r.header("Content-Length").and_then(|v| v.parse().ok());
    let mut corpo = Vec::new();
    r.into_reader().take(2_000_000).read_to_end(&mut corpo)?;
    if esperado.is_some_and(|n| n.min(2_000_000) != corpo.len() as u64) {
        return Err(ErrorKind::UnexpectedEof.into()); // resposta cortada no meio
    }
    String::from_utf8(corpo).map_err(std::io::Error::other)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leitura {
    pub tensao: f64,
    pub uptime: i64,
}

pub fn ler(ip: &str) -> Option<Leitura> {
    let corpo = baixar(&format!("http://{ip}/api"), Duration::from_millis(2500)).ok()?;
    let v: serde_json::Value = serde_json::from_str(&corpo).ok()?;
    let tensao = v.get("tensao")?;
    let tensao = tensao.as_f64().or_else(|| tensao.as_str()?.parse().ok())?;
    Some(Leitura { tensao, uptime: v.get("uptime").and_then(|u| u.as_f64()).unwrap_or(0.0) as i64 })
}

pub fn interpretar_historico(corpo: &str, agora: i64) -> Vec<(i64, i64, i64, i64)> {
    corpo.lines().filter_map(|linha| {
        let p: Vec<i64> = linha.trim().split(',').map(|p| p.trim().parse()).collect::<Result<_, _>>().ok()?;
        // relógio errado fica de fora
        (p.len() == 4 && p[0] <= agora + 3600).then(|| (p[0], p[1], p[2], p[3]))
    }).collect()
}

/// Tudo o que o ESP32 guardou depois de `desde`, em partes de 500.
pub fn historico(ip: &str, mut desde: i64, agora: i64) -> std::io::Result<Vec<(i64, i64, i64, i64)>> {
    let mut tudo = Vec::new();
    for _ in 0..60 {
        let url = format!("http://{ip}/historico?desde={desde}&agora={agora}");
        let parte = interpretar_historico(&baixar(&url, Duration::from_secs(8))?, agora);
        let novo = parte.iter().map(|l| l.0).max().unwrap_or(desde);
        let cheia = parte.len() >= 500;
        tudo.extend(parte);
        if novo <= desde || !cheia {
            break;
        }
        desde = novo;
    }
    Ok(tudo)
}
