//! Os mesmos testes da versão anterior, para o comportamento não mudar.
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, UdpSocket};
use std::time::Duration;

use energyflow::nucleo::banco::Banco;
use energyflow::nucleo::estado::{Estado, Prefs};
use energyflow::nucleo::passeio::{tela_cheia, Area, Janela, Passeio};
use energyflow::nucleo::rede::{self, Leitura};
use energyflow::nucleo::{atualiza, demo, detector, eventos};

const TELA: Area = Area { x: 0.0, y: 0.0, l: 1920.0, a: 1040.0 };
const OUTRA: Area = Area { x: -1280.0, y: 0.0, l: 1280.0, a: 984.0 };

fn linhas(t0: i64, mvs: &[i64]) -> Vec<(i64, i64, i64, i64)> {
    mvs.iter().enumerate().map(|(i, &mv)| (t0 + i as i64 * 300, mv, mv, mv)).collect()
}

fn leitura(tensao: f64) -> Option<Leitura> {
    Some(Leitura { tensao, uptime: 0 })
}

fn estado(prefs: Prefs, agora: i64) -> Estado {
    Estado::novo(Banco::memoria().unwrap(), prefs, agora, agora as f64)
}

#[test]
fn porcentagem() {
    assert_eq!(detector::porcentagem(9.0), 0);
    assert_eq!(detector::porcentagem(12.45), 100);
    assert_eq!(detector::porcentagem(11.4), 45);
}

#[test]
fn detector_queda_e_volta() {
    let mut d = detector::Detector::default();
    let mut t = 0;
    for (volts, quantos) in [(12.4, 90), (11.9, 60)] {
        for _ in 0..quantos {
            d.adicionar(t, volts);
            t += 2000;
        }
    }
    assert_eq!(d.modo, detector::DESCARREGANDO);
    for _ in 0..60 {
        d.adicionar(t, 12.42);
        t += 2000;
    }
    assert_ne!(d.modo, detector::DESCARREGANDO);
}

#[test]
fn queda_com_computador_desligado() {
    let l = linhas(1000, &[12400, 12400, 11900, 11800, 11750, 12100, 12300, 12400, 12400, 12400]);
    let novas = eventos::reconstruir(&l, 1000, &[]);
    let vistos: Vec<_> = novas.iter().map(|e| (e.tipo, e.t)).collect();
    assert_eq!(vistos, [(eventos::QUEDA, 1600), (eventos::VOLTOU, 2500)]);
    assert!(eventos::reconstruir(&l, 1000, &novas).is_empty());
    let dividida = linhas(0, &[12400, 12400, 12340, 12280, 12270, 12260]);
    let e = eventos::reconstruir(&dividida, 0, &[]);
    assert_eq!((e.len(), e[0].tipo, e[0].t), (1, eventos::QUEDA, 900));
}

#[test]
fn reconstroi_depois_da_primeira_leitura() {
    let mut e = estado(Prefs { ip: "1.2.3.4".into(), visto_em: 90_000, ..Prefs::default() }, 100_000);
    e.aplicar(leitura(12.4), 100_000, 100_000.0);
    e.importar(&linhas(90_300, &[12400, 11800, 12300])).unwrap();
    let tipos: Vec<_> = e.banco.eventos_desde(0).unwrap().iter().map(|e| e.tipo).collect();
    assert_eq!(tipos, [eventos::QUEDA, eventos::VOLTOU]);
}

#[test]
fn acordar_o_computador_nao_vira_alarme() {
    let mut e = estado(Prefs { ip: "1.2.3.4".into(), ..Prefs::default() }, 1000);
    e.aplicar(leitura(12.4), 1000, 1000.0);
    e.aplicar(None, 4600, 4600.0); // suspenso por uma hora
    assert!(!e.avisos.contains(&eventos::SEM_SINAL));
    for i in 1..=60 {
        e.aplicar(None, 4600 + i * 2, (4600 + i * 2) as f64);
    }
    assert_eq!(e.avisos.iter().filter(|&&a| a == eventos::SEM_SINAL).count(), 1);
}

#[test]
fn passeio_anda_fica_dentro_e_pode_ser_colocado() {
    let mut p = Passeio::novo(500.0, 500.0, 80.0, 80.0, 1);
    let mut andou = false;
    for _ in 0..6000 {
        andou |= p.passo(1.0 / 60.0, &[TELA, OUTRA], true, None);
        assert!((-1200.0..=1840.0).contains(&p.x) && (80.0..=960.0).contains(&p.y));
    }
    assert!(andou);
    p.pegar();
    (p.x, p.y) = (5000.0, -300.0);
    assert!(!p.passo(1.0 / 60.0, &[TELA], true, None));
    p.soltar(&[TELA]);
    assert_eq!((p.x, p.y), (1840.0, 80.0));
    assert!(!p.passo(1.0, &[TELA], true, None)); // fica um pouco onde foi colocado
}

#[test]
fn passeio_parado_e_seguindo() {
    let mut p = Passeio::novo(500.0, 500.0, 80.0, 80.0, 1);
    p.parado = true;
    assert!(!(0..30).any(|_| p.passo(1.0, &[TELA], true, None)));
    (p.parado, p.seguindo) = (false, true);
    for _ in 0..600 {
        p.passo(1.0 / 60.0, &[TELA], true, Some((1500.0, 500.0)));
    }
    assert!(p.x > 1350.0 && p.x < 1500.0);
}

#[test]
fn jogo_em_tela_cheia() {
    let j = |x, cobre, classe: &str| Janela { monitor: (x, 0), cobre, classe: classe.into(), visivel: true };
    let (jogo, programa, outro) = (j(0, true, "UnrealWindow"), j(0, false, "Chrome"), j(-1280, false, "Chrome"));
    let guardado = [(1isize, jogo.clone())].into_iter().collect();
    let vazio = Default::default();
    assert_eq!(tela_cheia(Some(&jogo), false, &vazio), [(0, 0)].into());
    assert_eq!(tela_cheia(Some(&outro), false, &guardado), [(0, 0)].into()); // clicou no outro monitor
    assert!(tela_cheia(Some(&programa), false, &guardado).is_empty());
    assert!(tela_cheia(Some(&j(0, true, "WorkerW")), false, &vazio).is_empty());
}

#[test]
fn acha_e_le_um_esp32_de_mentira() {
    let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
    let porta = udp.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut b = [0u8; 32];
        let (n, origem) = udp.recv_from(&mut b).unwrap();
        if &b[..n] == rede::PEDIDO {
            udp.send_to(rede::RESPOSTA, origem).unwrap();
        }
    });
    let placas = [(Ipv4Addr::new(127, 0, 0, 2), None)];
    assert_eq!(rede::procurar(&placas, Duration::from_millis(2500), porta).as_deref(), Some("127.0.0.1"));
}

/// Um servidor que responde cada pedido com o próximo texto.
fn servidor(respostas: Vec<&'static str>) -> String {
    let s = TcpListener::bind("127.0.0.1:0").unwrap();
    let ip = format!("127.0.0.1:{}", s.local_addr().unwrap().port());
    std::thread::spawn(move || {
        for r in respostas {
            let (mut c, _) = s.accept().unwrap();
            let _ = c.read(&mut [0u8; 1000]);
            let _ = c.write_all(r.as_bytes());
        }
    });
    ip
}

#[test]
fn le_o_esp32_e_aguenta_resposta_cortada() {
    let ip = servidor(vec![
        "HTTP/1.1 200 OK\r\nContent-Length: 16\r\nConnection: close\r\n\r\n{\"tensao\": 12.1}",
        "HTTP/1.1 200 OK\r\nContent-Length: 500\r\nConnection: close\r\n\r\n{\"ten",
        "lixo\r\n\r\n",
        "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n1000,12000,11900,12100\nlixo\n",
    ]);
    assert_eq!(rede::ler(&ip), Some(Leitura { tensao: 12.1, uptime: 0 }));
    assert_eq!(rede::ler(&ip), None);
    assert_eq!(rede::ler(&ip), None);
    assert_eq!(rede::historico(&ip, 0, 5000).unwrap(), [(1000, 12000, 11900, 12100)]);
}

#[test]
fn atualizacao_so_aceita_o_proprio_repositorio() {
    let corpo = format!(
        "{{\"versao\":\"1.1.0\",\"sha256\":\"{}\",\"url\":\"https://github.com/MorfyLabs/EnergyFlow/releases/latest/download/x.exe\"}}",
        "a".repeat(64));
    assert_eq!(atualiza::interpretar(&corpo, "1.0.0").unwrap().unwrap().versao, "1.1.0");
    assert_eq!(atualiza::interpretar(&corpo, "1.1.0").unwrap(), None);
    assert!(atualiza::interpretar(&corpo.replace("github.com/MorfyLabs", "exemplo.com"), "1.0.0").is_err());
}

#[test]
fn dados_de_exemplo_e_planilha() {
    let mut b = Banco::memoria().unwrap();
    demo::preencher(&mut b, 1_800_000_000).unwrap();
    assert!(b.quantidade().unwrap() > 5000);
    assert!(b.exportar().unwrap().lines().count() > 5000);
    assert!(!b.agrupado(1_799_000_000, 1_800_000_000, 3600, -10800).unwrap().is_empty());
}

#[test]
fn config_da_versao_anterior_sobrevive_a_um_campo_estragado() {
    let p = energyflow::nucleo::estado::Prefs::de_json(
        r#"{"ip":"192.168.0.7","mah":"muito","pet":true,"pet_x":-40,"pet_y":900,"quedaDesde":5,"outra":1}"#);
    assert_eq!((p.ip.as_str(), p.mah, p.pet, p.pet_x, p.pet_y, p.queda_desde), ("192.168.0.7", 2500, true, Some(-40), Some(900), 5));
    assert_eq!(energyflow::nucleo::estado::Prefs::de_json("lixo").limite, 20);
}

#[test]
fn o_relatorio_e_um_pdf_com_a_tabela_de_posicoes_certa() {
    use energyflow::nucleo::banco::Banco;
    use energyflow::nucleo::estado::{Estado, Prefs};
    let agora = 1_790_000_000;
    let mut banco = Banco::memoria().unwrap();
    energyflow::nucleo::demo::preencher(&mut banco, agora).unwrap();
    let mut e = Estado::novo(banco, Prefs::default(), agora, 0.0);
    e.demo = true;
    e.aplicar_demo(13.0);
    let pdf = energyflow::relatorio::gerar(&e, agora);
    let texto = std::str::from_utf8(&pdf).expect("só ASCII");
    assert!(texto.starts_with("%PDF-1.4") && texto.ends_with("%%EOF\n"));
    let inicio: usize = texto.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
    assert!(texto[inicio..].starts_with("xref"));
    for (i, linha) in texto[inicio..].lines().skip(3).take_while(|l| l.ends_with("n ")).enumerate() {
        let onde: usize = linha[..10].parse().unwrap();
        assert!(texto[onde..].starts_with(&format!("{} 0 obj", i + 1)));
    }
    if let Ok(saida) = std::env::var("EF_PDF") {
        std::fs::write(saida, &pdf).unwrap();
    }
}
