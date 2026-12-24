//! Relatório em PDF dos últimos 30 dias: resumo, gráfico, dia a dia e eventos.
//! O PDF é escrito aqui mesmo, com a fonte Helvetica que todo leitor já tem.

use std::fmt::Write;

use crate::nucleo::detector::porcentagem;
use crate::nucleo::eixo::DIA;
use crate::nucleo::estado::{duracao, Estado};
use crate::nucleo::eventos;
use crate::ui::{fuso, hora, nome_do_evento};

const LARGURA: f32 = 760.0; // A4 em unidades do desenho
const PAGINA: (f32, f32) = (595.28, 841.89);
const MARGEM: f32 = 34.0;
const TINTA: u32 = 0x1C2244;
const SUAVE: u32 = 0x59628B;
const LINHA: u32 = 0xD9DCEC;
const VERDE: u32 = 0x10B57E;
const AZUL: u32 = 0x1E9BEA;

struct Folha {
    paginas: Vec<String>,
    y: f32,
    limite: f32,
}

fn rgb(c: u32) -> String {
    format!("{:.3} {:.3} {:.3}", (c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0)
}

/// O texto na codificação do PDF (WinAnsi), com os parênteses protegidos.
fn codificar(texto: &str) -> String {
    let mut s = String::new();
    for c in texto.chars() {
        let b = match c {
            '(' | ')' | '\\' => {
                s.push('\\');
                c as u32
            }
            '•' => 0x95,
            '…' => 0x85,
            '–' => 0x96,
            c if (c as u32) < 256 => c as u32,
            _ => '?' as u32,
        };
        if (32..127).contains(&b) {
            s.push(b as u8 as char);
        } else {
            let _ = write!(s, "\\{b:03o}");
        }
    }
    s
}

impl Folha {
    fn nova() -> Folha {
        let escala = (PAGINA.0 - 2.0 * MARGEM) / LARGURA;
        let mut f = Folha { paginas: Vec::new(), y: 0.0, limite: (PAGINA.1 - 2.0 * MARGEM) / escala - 30.0 };
        f.pagina();
        f
    }

    /// Abre uma página com o sistema de coordenadas do desenho (y para baixo).
    fn pagina(&mut self) {
        let k = (PAGINA.0 - 2.0 * MARGEM) / LARGURA;
        self.paginas.push(format!("q {k:.5} 0 0 {:.5} {MARGEM} {:.2} cm 1 J 1 j\n", -k, PAGINA.1 - MARGEM));
    }

    fn fluxo(&mut self) -> &mut String {
        self.paginas.last_mut().expect("página")
    }

    fn texto(&mut self, x: f32, y: f32, texto: &str, tam: f32, cor: u32, forte: bool) {
        let fonte = if forte { 2 } else { 1 };
        let (cor, texto) = (rgb(cor), codificar(texto));
        let _ = writeln!(self.fluxo(), "BT /F{fonte} {tam} Tf {cor} rg 1 0 0 -1 {x:.1} {y:.1} Tm ({texto}) Tj ET");
    }

    fn linha(&mut self, cor: u32, largura: f32, pontos: &[(f32, f32)]) {
        let mut s = format!("{} RG {largura} w ", rgb(cor));
        for (i, (x, y)) in pontos.iter().enumerate() {
            let _ = write!(s, "{x:.2} {y:.2} {} ", if i == 0 { "m" } else { "l" });
        }
        s.push_str("S\n");
        self.fluxo().push_str(&s);
    }

    fn retangulo(&mut self, x: f32, y: f32, l: f32, a: f32, fundo: u32, borda: Option<u32>) {
        let (f, b) = (rgb(fundo), borda.map(rgb));
        let s = self.fluxo();
        let _ = match b {
            Some(b) => writeln!(s, "{f} rg {b} RG 1 w {x:.2} {y:.2} {l:.2} {a:.2} re B"),
            None => writeln!(s, "{f} rg {x:.2} {y:.2} {l:.2} {a:.2} re f"),
        };
    }

    fn rodape(&mut self) {
        let (y, n) = (self.limite + 26.0, self.paginas.len());
        self.texto(0.0, y, &format!("EnergyFlow · © MorfyLabs · página {n}"), 10.0, SUAVE, false);
    }

    /// Abre outra página se o que vem não couber.
    fn caber(&mut self, altura: f32) -> bool {
        if self.y + altura <= self.limite {
            return false;
        }
        self.rodape();
        self.fluxo().push_str("Q\n");
        self.pagina();
        self.y = 10.0;
        true
    }

    fn cabecalho(&mut self, colunas: &[(&str, f32)]) {
        let y = self.y;
        for (nome, x) in colunas {
            self.texto(*x, y + 14.0, nome, 10.0, SUAVE, true);
        }
        self.linha(LINHA, 1.0, &[(0.0, y + 20.0), (LARGURA, y + 20.0)]);
        self.y += 22.0;
    }

    fn tabela(&mut self, titulo: &str, colunas: &[(&str, f32)], linhas: &[Vec<String>]) {
        self.caber(80.0);
        let y = self.y;
        self.texto(0.0, y + 26.0, titulo, 16.0, TINTA, true);
        self.y += 36.0;
        self.cabecalho(colunas);
        if linhas.is_empty() {
            let y = self.y;
            self.texto(0.0, y + 16.0, "Nada neste período.", 12.0, SUAVE, false);
            self.y += 24.0;
        }
        for linha in linhas {
            if self.caber(20.0) {
                self.cabecalho(colunas);
            }
            let y = self.y;
            for ((_, x), texto) in colunas.iter().zip(linha) {
                self.texto(*x, y + 15.0, texto, 11.0, TINTA, false);
            }
            self.y += 20.0;
        }
        self.y += 14.0;
    }

    /// Fecha o arquivo: catálogo, páginas, fontes e a tabela de posições.
    fn pdf(mut self) -> Vec<u8> {
        self.rodape();
        self.fluxo().push_str("Q\n");
        let n = self.paginas.len();
        let filhas: String = (0..n).map(|i| format!("{} 0 R ", 6 + 2 * i)).collect();
        let fonte = |nome: &str| format!("<< /Type /Font /Subtype /Type1 /BaseFont /{nome} /Encoding /WinAnsiEncoding >>");
        let mut objetos = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            format!("<< /Type /Pages /Kids [{filhas}] /Count {n} >>"),
            fonte("Helvetica"),
            fonte("Helvetica-Bold"),
            "<< /Title (Relat\\363rio do nobreak - EnergyFlow) /Creator (EnergyFlow) >>".to_string(),
        ];
        for (i, conteudo) in self.paginas.iter().enumerate() {
            objetos.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents {} 0 R \
                /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> >>", PAGINA.0, PAGINA.1, 7 + 2 * i));
            objetos.push(format!("<< /Length {} >>\nstream\n{conteudo}endstream", conteudo.len()));
        }
        let mut s = String::from("%PDF-1.4\n");
        let mut posicoes = Vec::new();
        for (i, o) in objetos.iter().enumerate() {
            posicoes.push(s.len());
            let _ = write!(s, "{} 0 obj\n{o}\nendobj\n", i + 1);
        }
        let tabela = s.len();
        let _ = write!(s, "xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1);
        for p in posicoes {
            let _ = writeln!(s, "{p:010} 00000 n ");
        }
        let _ = write!(s, "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{tabela}\n%%EOF\n",
            objetos.len() + 1);
        s.into_bytes()
    }
}

fn br(mv: f64) -> String {
    format!("{:.2} V", mv / 1000.0).replace('.', ",")
}

pub fn gerar(estado: &Estado, agora: i64) -> Vec<u8> {
    let hoje = (agora + fuso()).div_euclid(DIA) * DIA - fuso();
    let de = hoje - 29 * DIA;
    let banco = &estado.banco;
    let pontos = banco.agrupado(de, agora + 1, 3600, fuso()).unwrap_or_default();
    let lista = banco.eventos_desde(de).unwrap_or_default();
    let intervalos = eventos::na_bateria(&lista, agora, estado.na_bateria());

    let mut f = Folha::nova();
    // o logo, em desenho
    f.retangulo(0.0, 0.0, 56.0, 56.0, 0x111736, None);
    f.retangulo(21.5, 9.0, 13.0, 8.0, VERDE, None);
    f.retangulo(13.0, 13.0, 30.0, 35.0, VERDE, None);
    f.retangulo(19.0, 25.0, 5.0, 5.0, 0x111736, None);
    f.retangulo(32.0, 25.0, 5.0, 5.0, 0x111736, None);
    f.linha(0x111736, 2.4, &[(22.0, 36.0), (25.0, 39.0), (31.0, 39.0), (34.0, 36.0)]);
    f.texto(70.0, 26.0, "Relatório do nobreak", 24.0, TINTA, true);
    let exemplo = if estado.demo { " · DADOS DE EXEMPLO" } else { "" };
    f.texto(70.0, 48.0, &format!("Últimos 30 dias, até {}{exemplo}", hora(agora, "%d/%m/%Y %H:%M")), 12.0, SUAVE, false);
    if estado.conectado {
        let t = format!("Agora: {}% · {} · {}", estado.porcento, br(estado.volts * 1000.0), estado.nome());
        f.texto(0.0, 84.0, &t, 13.0, TINTA, true);
    }

    let media = (!pontos.is_empty()).then(|| pontos.iter().map(|p| p.med as f64).sum::<f64>() / pontos.len() as f64);
    let menor = pontos.iter().map(|p| p.min).min();
    let maior = pontos.iter().map(|p| p.max).max();
    let ou = |v: Option<f64>| v.map_or("--".to_string(), br);
    let cartoes = [("Tensão média", ou(media)), ("Mínima", ou(menor.map(|v| v as f64))),
        ("Máxima", ou(maior.map(|v| v as f64))), ("Quedas", eventos::quedas(&lista, de, agora + 1).to_string()),
        ("Na bateria", duracao(eventos::somar(&intervalos, de, agora))),
        ("Maior queda", duracao(intervalos.iter().map(|(i, f)| f - i).max().unwrap_or(0)))];
    for (i, (nome, valor)) in cartoes.iter().enumerate() {
        let x = i as f32 * (LARGURA + 8.0) / 6.0;
        f.retangulo(x, 98.0, (LARGURA - 40.0) / 6.0, 56.0, 0xF6F7FC, Some(LINHA));
        f.texto(x + 10.0, 118.0, nome, 10.0, SUAVE, false);
        f.texto(x + 10.0, 142.0, valor, 14.0, TINTA, true);
    }

    f.texto(0.0, 192.0, "Tensão", 16.0, TINTA, true);
    let (ax, ay, al, aa) = (46.0, 204.0, LARGURA - 50.0, 200.0);
    if pontos.is_empty() {
        f.texto(ax, ay + aa / 2.0, "Sem histórico neste período.", 12.0, SUAVE, false);
    } else {
        let menor = pontos.iter().map(|p| p.med).min().unwrap_or(0) as f64 - 100.0;
        let maior = pontos.iter().map(|p| p.med).max().unwrap_or(0) as f64 + 100.0;
        let px = |t: i64| ax + al * (t - de) as f32 / (agora - de).max(1) as f32;
        let py = |mv: f64| ay + aa - aa * ((mv - menor) / (maior - menor).max(1.0)) as f32;
        for &(ini, fim) in &intervalos {
            let x = px(ini).max(ax);
            f.retangulo(x, ay, (px(fim) - x).max(1.5), aa, 0xFBE5C3, None);
        }
        for k in 0..5 {
            let mv = menor + (maior - menor) * k as f64 / 4.0;
            f.linha(LINHA, 1.0, &[(ax, py(mv)), (ax + al, py(mv))]);
            f.texto(0.0, py(mv) + 4.0, &br(mv), 10.0, SUAVE, false);
        }
        let mut trecho: Vec<(f32, f32)> = Vec::new();
        let mut anterior = None;
        for p in &pontos {
            if anterior.is_some_and(|a| p.t - a > 2 * 3600) {
                f.linha(AZUL, 1.6, &trecho);
                trecho.clear();
            }
            trecho.push((px((p.t + 1800).min(agora)), py(p.med as f64)));
            anterior = Some(p.t);
        }
        f.linha(AZUL, 1.6, &trecho);
        for k in 0..6 {
            let t = de + (agora - de) * k / 5;
            f.texto((px(t) - 12.0).min(LARGURA - 30.0), ay + aa + 16.0, &hora(t, "%d/%m"), 10.0, SUAVE, false);
        }
    }
    f.texto(ax, ay + aa + 34.0, "Faixa amarela: na bateria.", 10.0, SUAVE, false);
    f.y = ay + aa + 40.0;

    let mut dias = Vec::new();
    for i in 0..30 {
        let inicio = hoje - i * DIA;
        let Some(d) = banco.agrupado(inicio, inicio + DIA, DIA, fuso()).unwrap_or_default().into_iter().next() else {
            continue;
        };
        dias.push(vec![hora(inicio, "%d/%m/%Y"), br(d.med as f64), br(d.min as f64),
            format!("{}%", porcentagem(d.min as f64 / 1000.0)),
            eventos::quedas(&lista, inicio, inicio + DIA).to_string(),
            duracao(eventos::somar(&intervalos, inicio, inicio + DIA))]);
    }
    f.tabela("Dia a dia", &[("Dia", 0.0), ("Média", 150.0), ("Mínima", 270.0), ("Menor carga", 390.0),
        ("Quedas", 510.0), ("Na bateria", 620.0)], &dias);
    let linhas: Vec<Vec<String>> = lista.iter().rev().map(|e| vec![hora(e.t, "%d/%m/%Y %H:%M"),
        nome_do_evento(e.tipo).to_string(), if e.mv != 0 { br(e.mv as f64) } else { "--".into() }]).collect();
    f.tabela("Eventos", &[("Quando", 0.0), ("O que aconteceu", 190.0), ("Tensão", 560.0)], &linhas);
    f.pdf()
}
