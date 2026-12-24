//! O mascote da bateria, desenhado como no celular (MedidorView.java): onze modelos com
//! líquido, rostinho, anel de carga, o jeito de se mexer de cada um, os efeitos de energia
//! e o efeito especial só dele.

use std::f32::consts::{PI, TAU};

use tiny_skia::Path;

use super::formas;
use super::tela::{arco_pontos, poligono, retangulo_redondo, Caminho, Peso, Tela};
use super::tema::{argb, Cor, Tema, BRANCA};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Humor {
    Dormindo,
    Feliz,
    Carregando,
    Atento,
    Preocupado,
}

pub const BOLHA: usize = 0;
pub const QUADRADINHO: usize = 1;
pub const PILHA: usize = 2;
pub const GATINHO: usize = 3;
pub const CORACAO: usize = 4;
pub const NUVEM: usize = 5;
pub const FANTASMA: usize = 6;
pub const CAFE: usize = 7;
pub const ROBO: usize = 8;
pub const PLANETA: usize = 9;
pub const LAMPADA: usize = 10;

pub const MODELOS: [&str; 11] = ["Bolha", "Quadradinho", "Pilha", "Gatinho", "Coração", "Nuvem",
    "Fantasminha", "Cafezinho", "Robozinho", "Planeta", "Lâmpada"];

/// O que cada um faz (mostrado na escolha do mascote).
pub const ESPECIAIS: [&str; 11] = ["solta bolhas que estouram", "dá um salto mortal com confete",
    "solta raios elétricos", "pesca peixinhos e mia", "explode em corações", "abre um arco-íris",
    "some e faz buu!", "faz um coração de vapor", "escaneia e conta em binário", "lança um foguete",
    "tem uma ideia brilhante"];

// por modelo: tamanho do corpo, altura do número, altura do rosto, letra e rosto
const ESCALA: [f32; 11] = [0.93, 0.93, 0.93, 0.88, 0.85, 0.85, 0.86, 0.76, 0.82, 0.86, 0.81];
const NUMERO: [f32; 11] = [-0.08, -0.08, -0.06, -0.04, -0.12, -0.02, -0.18, 0.07, -0.02, -0.06, -0.16];
const ROSTO: [f32; 11] = [0.34, 0.34, 0.40, 0.40, 0.22, 0.34, 0.26, 0.50, 0.40, 0.24, 0.24];
const LETRA: [f32; 11] = [0.54, 0.54, 0.46, 0.52, 0.46, 0.50, 0.50, 0.50, 0.50, 0.42, 0.44];
const CARA: [f32; 11] = [1.0, 1.0, 0.9, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.78, 0.85];
const ESPECIAL: f32 = 2.4; // segundos do efeito especial de cada bichinho

type Ponto = (f32, f32);

fn sin(v: f32) -> f32 {
    v.sin()
}

fn cos(v: f32) -> f32 {
    v.cos()
}

/// Resto sempre positivo, como o `%` do Python.
fn resto(v: f32, m: f32) -> f32 {
    v.rem_euclid(m)
}

fn branco(v: f32) -> Cor {
    BRANCA.v(v)
}

fn brilhinho(p: &mut Tela, x: f32, y: f32, tam: f32, cor: Cor) {
    let mut c = Caminho::novo(x, y - tam);
    for (px, py) in [(x + tam, y), (x, y + tam), (x - tam, y), (x, y - tam)] {
        c.quad(x, y, px, py);
    }
    p.encher(c.fim(), cor);
}

fn raio(p: &mut Tela, x: f32, y: f32, tam: f32, cor: Cor) {
    let pontos = [(0.15, -1.0), (-0.55, 0.15), (-0.05, 0.15), (-0.2, 1.0), (0.55, -0.2), (0.05, -0.2)]
        .map(|(a, b)| (x + tam * a, y + tam * b));
    p.encher(poligono(&pontos, true), cor);
}

fn coracao_caminho(x: f32, y: f32, tam: f32) -> Option<Path> {
    let mut c = Caminho::novo(x, y + tam);
    c.cubica(x - tam * 1.6, y - tam * 0.1, x - tam * 0.7, y - tam * 1.3, x, y - tam * 0.45);
    c.cubica(x + tam * 0.7, y - tam * 1.3, x + tam * 1.6, y - tam * 0.1, x, y + tam);
    c.fim()
}

fn coracao(p: &mut Tela, x: f32, y: f32, tam: f32, cor: Cor) {
    p.encher(coracao_caminho(x, y, tam), cor);
}

// ---------------------------------------------------------------- contornos

/// Monta o contorno como uma lista de pontos, a partir de retas e curvas.
struct Traco(Vec<Ponto>);

impl Traco {
    fn linha(&mut self, x: f32, y: f32) {
        self.0.push((x, y));
    }
    fn curva(&mut self, pts: &[Ponto]) {
        let a = *self.0.last().expect("contorno começado");
        for i in 1..=32 {
            let t = i as f32 / 32.0;
            let u = 1.0 - t;
            let q = if pts.len() == 2 {
                let (b, c) = (pts[0], pts[1]);
                (u * u * a.0 + 2.0 * u * t * b.0 + t * t * c.0, u * u * a.1 + 2.0 * u * t * b.1 + t * t * c.1)
            } else {
                let (b, c, d) = (pts[0], pts[1], pts[2]);
                (u * u * u * a.0 + 3.0 * u * u * t * b.0 + 3.0 * u * t * t * c.0 + t * t * t * d.0,
                 u * u * u * a.1 + 3.0 * u * u * t * b.1 + 3.0 * u * t * t * c.1 + t * t * t * d.1)
            };
            self.0.push(q);
        }
    }
}

/// Contorno de cada modelo, em coordenadas de -1 a 1.
fn forma(estilo: usize, t: f32) -> Vec<Ponto> {
    match estilo {
        QUADRADINHO => retangulo_redondo(-0.94, -0.94, 0.94, 0.94, 0.46),
        PILHA => formas::PILHA.to_vec(),
        GATINHO => formas::GATINHO.to_vec(),
        NUVEM => formas::NUVEM.to_vec(),
        CORACAO => {
            let mut f = Traco(vec![(0.0, -0.55)]);
            f.curva(&[(0.22, -1.08), (1.10, -1.02), (1.10, -0.30)]);
            f.curva(&[(1.10, 0.30), (0.52, 0.66), (0.0, 1.02)]);
            f.curva(&[(-0.52, 0.66), (-1.10, 0.30), (-1.10, -0.30)]);
            f.curva(&[(-1.10, -1.02), (-0.22, -1.08), (0.0, -0.55)]);
            f.0
        }
        FANTASMA => {
            let mut f = Traco(vec![(-0.88, 0.92)]);
            f.linha(-0.88, -0.10);
            f.curva(&[(-0.88, -0.66), (-0.50, -1.04), (0.0, -1.04)]);
            f.curva(&[(0.50, -1.04), (0.88, -0.66), (0.88, -0.10)]);
            f.linha(0.88, 0.92);
            for i in 1..25 {
                // a barra ondula
                let n = i as f32;
                let x = 0.88 - 1.76 * n / 24.0;
                let borda = sin(n / 24.0 * PI);
                f.linha(x, 0.92 + 0.13 * sin(n * PI / 8.0).abs() + 0.045 * borda * sin(t * 4.0 + n * 0.7));
            }
            f.0
        }
        CAFE => {
            let mut f = Traco(vec![(-0.86, -0.52)]);
            f.curva(&[(-0.86, -0.60), (-0.76, -0.60)]);
            f.linha(0.56, -0.60);
            f.curva(&[(0.66, -0.60), (0.66, -0.52)]);
            f.linha(0.66, 0.36);
            f.curva(&[(0.66, 0.72), (0.40, 0.92), (0.08, 0.92)]);
            f.linha(-0.28, 0.92);
            f.curva(&[(-0.60, 0.92), (-0.86, 0.72), (-0.86, 0.36)]);
            f.0
        }
        ROBO => retangulo_redondo(-0.86, -0.68, 0.86, 0.96, 0.30),
        PLANETA => arco_pontos(-0.80, -0.80, 0.80, 0.80, 0.0, 360.0),
        LAMPADA => {
            let mut f = Traco(vec![(0.0, -0.98)]);
            f.curva(&[(0.52, -0.98), (0.90, -0.62), (0.90, -0.14)]);
            f.curva(&[(0.90, 0.24), (0.56, 0.40), (0.46, 0.72)]);
            f.curva(&[(0.44, 0.84), (0.32, 0.84)]);
            f.linha(-0.32, 0.84);
            f.curva(&[(-0.44, 0.84), (-0.46, 0.72)]);
            f.curva(&[(-0.56, 0.40), (-0.90, 0.24), (-0.90, -0.14)]);
            f.curva(&[(-0.90, -0.62), (-0.52, -0.98), (0.0, -0.98)]);
            f.0
        }
        _ => arco_pontos(-1.0, -1.0, 1.0, 1.0, 0.0, 360.0),
    }
}

#[derive(Clone, Copy)]
struct Caixa {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl Caixa {
    fn de(p: &[Ponto]) -> Caixa {
        let mut c = Caixa { x0: f32::MAX, y0: f32::MAX, x1: f32::MIN, y1: f32::MIN };
        for &(x, y) in p {
            c = Caixa { x0: c.x0.min(x), y0: c.y0.min(y), x1: c.x1.max(x), y1: c.y1.max(y) };
        }
        c
    }
    fn largura(&self) -> f32 {
        self.x1 - self.x0
    }
    fn altura(&self) -> f32 {
        self.y1 - self.y0
    }
}

/// O contorno em volta do corpo, do alto ao centro e no sentido do relógio.
struct Anel {
    pontos: Vec<Ponto>,
    soma: Vec<f32>,
}

impl Anel {
    fn novo(mut pontos: Vec<Ponto>) -> Anel {
        pontos.push(pontos[0]);
        let mut soma = vec![0.0];
        for p in pontos.windows(2) {
            soma.push(soma[soma.len() - 1] + (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1));
        }
        Anel { pontos, soma }
    }

    fn total(&self) -> f32 {
        *self.soma.last().expect("anel com pontos")
    }

    fn ponto(&self, d: f32) -> Ponto {
        let i = self.soma.partition_point(|&s| s < d).clamp(1, self.pontos.len() - 1);
        let (a, b) = (self.pontos[i - 1], self.pontos[i]);
        let passo = self.soma[i] - self.soma[i - 1];
        let f = if passo > 0.0 { (d - self.soma[i - 1]) / passo } else { 0.0 };
        (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
    }

    fn trecho(&self, de: f32, ate: f32) -> Option<Path> {
        let (de, ate) = (de.max(0.0), ate.min(self.total()));
        if ate <= de {
            return None;
        }
        let mut v = vec![self.ponto(de)];
        for i in self.soma.partition_point(|&s| s < de)..self.soma.partition_point(|&s| s < ate) {
            v.push(self.pontos[i]);
        }
        v.push(self.ponto(ate));
        poligono(&v, false)
    }
}

/// O anel fica um pouco afastado do corpo.
fn anel(estilo: usize, unidade: &[Ponto], folga: f32, s: f32, cx: f32, cy: f32) -> Anel {
    let n = if estilo == FANTASMA { 96 } else { 160 };
    let mut fechado = Anel::novo(unidade.to_vec());
    let total = fechado.total();
    let pts: Vec<Ponto> = (0..n).map(|i| fechado.ponto(total * i as f32 / n as f32)).collect();
    fechado.pontos.clear();
    let nota = |p: &Ponto| p.0.abs() * 40.0 + p.1;
    let inicio = (0..n).min_by(|&a, &b| nota(&pts[a]).total_cmp(&nota(&pts[b]))).unwrap_or(0);
    let passo = if pts[(inicio + 3) % n].0 >= pts[inicio].0 { 1 } else { n - 1 };
    let caixa = Caixa::de(unidade);
    let (ex, ey) = (1.0 + 2.0 * (folga / s) / caixa.largura(), 1.0 + 2.0 * (folga / s) / caixa.altura());
    let c = ((caixa.x0 + caixa.x1) / 2.0, (caixa.y0 + caixa.y1) / 2.0);
    Anel::novo((0..n).map(|k| {
        let q = pts[(inicio + passo * k) % n];
        (cx + s * (c.0 + (q.0 - c.0) * ex), cy + s * (c.1 + (q.1 - c.1) * ey))
    }).collect())
}

// ---------------------------------------------------------------- estado e desenho

/// Medidas de um quadro.
#[derive(Clone, Copy)]
struct Q {
    t: f32,
    cx: f32,
    cy: f32,
    s: f32,
    largura: f32,
    altura: f32,
}

/// O desenho e o estado dele; serve à tela inicial, às miniaturas e ao mascote solto.
pub struct Mascote {
    pub estilo: usize,
    pub parado: bool, // miniatura: não se mexe
    pub solto: bool,  // na área de trabalho: sem o halo, que bloquearia cliques
    pub andando: i8,  // -1 esquerda, 1 direita
    alvo: f32,
    pub nivel: f32,
    agitacao: f32,
    pulo: f32,
    valido: bool,
    pub humor: Humor,
    fluxo: i8,
    conectado: bool,
    baixa: bool,
    inclina: f32,
    antes: Option<f64>,
    pub especial: Option<f32>, // 0 a 1 enquanto o efeito especial acontece
    espera: f32,
    semente: u32,
    tema: Tema,
}

impl Mascote {
    pub fn novo(estilo: usize, parado: bool) -> Mascote {
        Mascote { estilo: estilo.min(10), parado, solto: false, andando: 0, alvo: 0.0, nivel: 0.0,
            agitacao: 0.0, pulo: 0.0, valido: false, humor: Humor::Dormindo, fluxo: 0, conectado: false,
            baixa: false, inclina: 0.0, antes: None, especial: None, espera: 7.0,
            semente: 0x2545F491 ^ estilo as u32, tema: super::tema::tema(false) }
    }

    /// Um pulinho (ao ser solto depois de arrastado).
    pub fn pular(&mut self) {
        self.pulo = 1.0;
    }

    /// Faz o efeito especial agora.
    pub fn cutucar(&mut self) {
        if self.humor != Humor::Dormindo && self.especial.is_none() {
            (self.especial, self.pulo) = (Some(0.0), 0.6);
        }
    }

    fn sortear(&mut self, de: f32, ate: f32) -> f32 {
        self.semente ^= self.semente << 13;
        self.semente ^= self.semente >> 17;
        self.semente ^= self.semente << 5;
        de + (ate - de) * (self.semente as f32 / u32::MAX as f32)
    }

    fn avancar(&mut self, dt: f32) {
        if let Some(v) = self.especial {
            let v = v + dt / ESPECIAL;
            if v >= 1.0 {
                self.especial = None;
                self.espera = self.sortear(9.0, 16.0);
            } else {
                self.especial = Some(v);
            }
        } else if self.humor != Humor::Dormindo {
            self.espera -= dt;
            if self.espera <= 0.0 {
                self.especial = Some(0.0);
            }
        }
    }

    pub fn definir(&mut self, porcento: i32, conectado: bool, humor: Humor, limite: i32, fluxo: i8) {
        let novo = if conectado { porcento as f32 } else { 0.0 };
        if (novo - self.alvo).abs() >= 1.0 {
            self.agitacao = (self.agitacao + (novo - self.alvo).abs() / 25.0).min(1.0);
        }
        let h = if conectado { humor } else { Humor::Dormindo };
        if h != self.humor {
            self.pulo = 1.0;
        }
        (self.valido, self.alvo, self.humor, self.conectado) = (conectado, novo, h, conectado);
        self.fluxo = if conectado { fluxo } else { 0 };
        self.baixa = conectado && porcento <= limite;
    }

    pub fn usar_tema(&mut self, t: Tema) {
        self.tema = t;
    }

    /// As duas cores do estado atual.
    pub fn cores(&self) -> (Cor, Cor) {
        let t = &self.tema;
        if self.baixa {
            (t.vermelho, t.rosa)
        } else if self.fluxo > 0 {
            (t.azul, t.lilas)
        } else if self.fluxo < 0 {
            (t.amarelo, argb(0xFFFF9466))
        } else {
            (t.verde, t.azul)
        }
    }

    /// `agora` é um relógio em segundos.
    pub fn pintar(&mut self, p: &mut Tela, largura: f32, altura: f32, agora: f64) {
        let dt = self.antes.map_or(0.016, |a| (agora - a).clamp(0.0, 0.1) as f32);
        self.antes = Some(agora);
        let t = if self.parado { 1.0 } else { (agora % 3600.0) as f32 };
        self.nivel += (self.alvo - self.nivel) * (1.0 - (-dt * 2.6).exp());
        self.inclina += (self.andando as f32 - self.inclina) * (1.0 - (-dt * 4.0).exp());
        if self.parado || (self.alvo - self.nivel).abs() < 0.3 {
            self.nivel = self.alvo;
        }
        self.agitacao *= (-dt * 1.4).exp();
        self.pulo *= (-dt * 3.2).exp();
        if self.parado {
            (self.agitacao, self.pulo, self.especial) = (0.0, 0.0, None);
        } else {
            self.avancar(dt);
        }

        let (cx, cy) = (largura / 2.0, altura / 2.0);
        // solto na área de trabalho sobra margem para rabo, antena e faíscas
        let raio = (largura.min(altura) / 2.0 / if self.solto { 1.45 } else { 1.0 } - 3.0).min(150.0); // em pixels lógicos
        if raio <= 8.0 {
            return;
        }
        let esp = (raio * 0.065).min(9.0);
        let s = (raio - esp * 1.9) * ESCALA[self.estilo];
        let grande = !self.parado && raio > if self.solto { 45.0 } else { 70.0 };
        let q = Q { t, cx, cy, s, largura, altura };

        if !self.parado && !self.solto {
            self.halo(p, q);
        }
        if grande && self.valido {
            self.energia(p, false, q);
        }
        p.guardado(|p| {
            if !self.parado {
                self.mexer(p, q);
            }
            let v = self.especial;
            if let Some(v) = v {
                if self.estilo == FANTASMA {
                    p.opacidade *= 1.0 - 0.85 * sin((v / 0.6).min(1.0) * PI); // some e reaparece
                }
                self.efeito(p, false, v, q, None);
            }
            self.enfeite(p, false, q, None);

            let unidade = forma(self.estilo, t);
            let corpo: Vec<Ponto> = unidade.iter().map(|&(x, y)| (cx + s * x, cy + s * y)).collect();
            let caixa = Caixa::de(&corpo);
            self.arco_de_carga(p, q, &anel(self.estilo, &unidade, esp * 1.55, s, cx, cy), esp);
            let fundo = if self.tema.claro {
                BRANCA
            } else {
                argb(0xFF151B38).alfa(if self.estilo == PLANETA || self.solto { 255 } else { 0xCC })
            };
            let caminho = poligono(&corpo, true);
            p.encher(caminho.clone(), fundo);
            if let Some(c) = &caminho {
                self.liquido(p, q, c, caixa);
            }
            self.conteudo(p, q);
            self.enfeite(p, true, q, Some(caixa));
            if let (Some(v), Some(c)) = (v, &caminho) {
                self.efeito(p, true, v, q, Some((c, caixa)));
            }
        });
        if grande {
            self.energia(p, true, q);
        }
    }

    /// O jeito de se mexer de cada modelo.
    fn mexer(&self, p: &mut Tela, q: Q) {
        let Q { t, cx, cy, s, .. } = q;
        let (mut sx, mut sy) = (1.0f32, 1.0f32);
        let (mut dx, mut dy, mut giro) = (0.0f32, 0.0f32, 0.0f32);
        let mut pe = cy + s;
        let (e, humor, fluxo) = (self.estilo, self.humor, self.fluxo);
        match e {
            BOLHA => (sx, sy, dy) = (1.0 + 0.022 * sin(t * 2.4), 1.0 - 0.022 * sin(t * 2.4), s * 0.015 * sin(t * 1.2)),
            QUADRADINHO => {
                let f = resto(t, 2.8);
                if f < 0.55 {
                    let h = sin(f / 0.55 * PI);
                    (dy, sx, sy) = (-s * 0.09 * h, 1.0 - 0.025 * h, 1.0 + 0.03 * h);
                } else if f < 0.85 {
                    let h = sin((f - 0.55) / 0.30 * PI);
                    (sx, sy) = (1.0 + 0.05 * h, 1.0 - 0.06 * h);
                }
            }
            PILHA => {
                if fluxo > 0 {
                    dx = s * 0.012 * sin(t * 34.0) * if sin(t * 2.2) > 0.3 { 1.0 } else { 0.0 };
                }
                giro = 2.2 * sin(t * 1.3);
            }
            GATINHO => {
                (sy, sx) = (1.0 + 0.02 * sin(t * 2.0), 1.0 - 0.01 * sin(t * 2.0));
                giro = 4.0 * sin(t * 0.7) * sin(t * 0.35).abs();
            }
            CORACAO => {
                let ritmo = if humor == Humor::Preocupado { 0.75 } else if fluxo > 0 { 0.95 } else { 1.4 };
                let f = resto(t, ritmo) / ritmo;
                let bate = if f < 0.15 {
                    sin(f / 0.15 * PI)
                } else if 0.2 < f && f < 0.35 {
                    0.6 * sin((f - 0.2) / 0.15 * PI)
                } else {
                    0.0
                };
                sx = 1.0 + 0.06 * bate;
                sy = sx;
                pe = cy;
            }
            NUVEM => {
                (sx, sy) = (1.0 + 0.02 * sin(t * 1.6), 1.0 - 0.015 * sin(t * 1.6));
                (dx, dy) = (s * 0.06 * sin(t * 0.9), s * 0.04 * sin(t * 1.8));
            }
            FANTASMA => (dy, giro) = (s * 0.08 * sin(t * 2.0), 3.5 * sin(t * 1.1)),
            CAFE => {
                giro = 1.6 * sin(t * 2.6) * (0.4 + 0.6 * sin(t * 0.5).abs());
                pe = cy + s * 1.15;
            }
            ROBO => {
                let f = sin(t * 1.7);
                giro = if f > 0.5 { 3.0 } else if f < -0.5 { -3.0 } else { f * 6.0 };
            }
            PLANETA => (dx, dy) = (s * 0.04 * cos(t * 0.8), s * 0.04 * sin(t * 0.8)),
            LAMPADA => (giro, pe) = (4.5 * sin(t * 1.5), cy - s * 1.1),
            _ => {}
        }
        if let Some(v) = self.especial {
            let forca = sin(v * PI);
            if e == QUADRADINHO {
                // salto mortal
                let n = ((v - 0.1) / 0.6).clamp(0.0, 1.0);
                giro += 360.0 * n * n * (3.0 - 2.0 * n);
                dy -= s * 0.28 * sin(n * PI);
                pe = cy;
            } else if e == CORACAO {
                sx += 0.12 * forca * sin(v * 18.0).abs();
                sy += 0.12 * forca * sin(v * 18.0).abs();
            } else if e == FANTASMA && v > 0.55 {
                let n = sin((v - 0.55) / 0.45 * PI); // aparece maior: buu!
                sx += 0.14 * n;
                sy += 0.14 * n;
            } else if e == GATINHO {
                giro += 7.0 * forca * sin(v * 14.0);
            }
        }
        if humor == Humor::Dormindo {
            (sx, sy, dx, dy, giro, pe) = (1.0, 1.0 + 0.012 * sin(t * 1.3), 0.0, 0.0, 0.0, cy + s);
        }
        if self.solto {
            // flutua, e se inclina para onde vai
            dy += s * 0.09 * sin(t * 1.9);
            dx += s * 0.025 * sin(t * 1.1);
            giro += self.inclina * 8.0 + 1.5 * sin(t * 1.3);
        }
        sx *= 1.0 + 0.07 * self.pulo * sin(self.pulo * 14.0);
        sy *= 1.0 - 0.07 * self.pulo * sin(self.pulo * 14.0);
        p.mover(dx, dy);
        p.mover(cx, pe);
        p.girar(giro);
        p.escalar(sx, sy);
        p.mover(-cx, -pe);
    }

    fn halo(&self, p: &mut Tela, q: Q) {
        if !self.valido {
            return;
        }
        let Q { t, cx, cy, s, .. } = q;
        let forca = if self.fluxo > 0 {
            0.26 + 0.10 * sin(t * 4.0)
        } else if self.humor == Humor::Preocupado {
            0.20 + 0.16 * sin(t * 5.0).max(0.0)
        } else {
            0.13 + 0.03 * sin(t * 1.5)
        };
        let alcance = s * 1.45;
        let cor = self.cores().0;
        p.brilho(tiny_skia::PathBuilder::from_circle(cx, cy, alcance), cx, cy, alcance,
            &[(0.0, cor.v(forca)), (0.65, cor.v(forca * 0.5)), (1.0, cor.v(0.0))]);
    }

    /// Faíscas entrando (carregando), saindo (na bateria) ou estrelinhas (cheia).
    fn energia(&self, p: &mut Tela, frente: bool, q: Q) {
        let Q { t, cx, cy, s, largura, altura } = q;
        let longe_x = (largura / 2.0 - 8.0).min(s * 1.75);
        let longe_y = (altura / 2.0 - 4.0).min(s * 1.3);
        let fluxo = self.fluxo;
        let (cor, cor2) = self.cores();
        if fluxo != 0 && self.valido {
            let n = if fluxo > 0 { 16 } else { 8 };
            let entrando = fluxo > 0;
            for i in (if frente { 0 } else { 1 }..n).step_by(2) {
                let f = i as f32;
                let v = resto(t * if entrando { 0.75 } else { 0.32 } + f * 0.618, 1.0);
                let ang = f * 2.399 + if entrando { v * 1.1 } else { -v * 0.5 };
                let n1 = if entrando { 1.0 - v * v } else { v };
                let em = |n: f32, ang: f32| {
                    let rx = s * 1.02 + (longe_x - s * 1.02) * n;
                    let ry = s * 1.02 + (longe_y - s * 1.02) * n;
                    (cx + rx * cos(ang), cy + ry * sin(ang))
                };
                let (x, y) = em(n1, ang);
                let forca = if entrando { (v * 3.0).min(1.0) } else { 1.0 - v };
                let volta = if entrando { ang - 0.16 } else { ang + 0.08 };
                let n2 = if entrando { (n1 + 0.22).min(1.0) } else { (n1 - 0.14).max(0.0) };
                let (x2, y2) = em(n2, volta);
                p.linha(if i % 4 < 2 { cor } else { cor2 }.v(forca * 0.75), s * 0.028, x, y, x2, y2);
                p.circulo(cor.v(forca), x, y, s * (0.022 + 0.01 * (i % 3) as f32));
            }
            if entrando && frente {
                for i in 0..2 {
                    let v = resto(t * 0.7 + i as f32 * 0.5, 1.0);
                    let lado = if i == 0 { -1.0 } else { 1.0 };
                    let x = cx + lado * (longe_x * 0.92 - (longe_x * 0.92 - s * 0.9) * v);
                    let y = cy - longe_y * 0.75 + longe_y * 0.45 * v * v;
                    raio(p, x, y, s * 0.11 * (1.0 - v * 0.35), self.tema.amarelo.v(sin(v * PI)));
                }
            }
        }
        if frente && self.valido && self.humor == Humor::Feliz && self.alvo >= 99.0 {
            for i in 0..9 {
                let f = i as f32;
                let v = resto(t * 0.55 + f * 0.37, 1.0);
                let ang = f * 2.399;
                brilhinho(p, cx + longe_x * 0.86 * cos(ang), cy + longe_y * 0.9 * sin(ang), s * 0.10 * sin(v * PI),
                    if i % 2 == 0 { self.tema.amarelo } else { cor }.v(0.95));
            }
        }
    }

    fn arco_de_carga(&self, p: &mut Tela, q: Q, anel: &Anel, esp: f32) {
        let t = q.t;
        p.riscar(anel.trecho(0.0, anel.total()), self.tema.tinta.alfa(0x17), esp);
        if !self.valido {
            return;
        }
        let cor = self.cores().0;
        let feito = anel.total() * (self.nivel / 100.0).max(0.01);
        let trecho = anel.trecho(0.0, feito);
        let brilho = 0.18 + if self.fluxo > 0 { 0.12 * (1.0 + sin(t * 6.0)) } else { 0.0 };
        p.riscar(trecho.clone(), cor.v(brilho), esp * 1.9);
        p.riscar(trecho, cor, esp);
        if self.fluxo == 0 {
            return;
        }
        for i in 0..3 {
            let v = resto(t * 0.45 + i as f32 / 3.0, 1.0);
            let fim = if self.fluxo > 0 { v * feito } else { (1.0 - v) * feito };
            p.riscar(anel.trecho(fim - anel.total() * 0.05, fim), branco(sin(v * PI) * 0.85), esp * 0.5);
        }
    }

    fn liquido(&self, p: &mut Tela, q: Q, corpo: &Path, limites: Caixa) {
        let Q { t, cx, cy, s, .. } = q;
        let (base, alt) = (limites.y1, limites.altura());
        let y = base - alt * self.nivel / 100.0;
        let onda = if self.nivel >= 99.0 || self.nivel <= 1.0 {
            2.0
        } else {
            s * (0.035 + 0.09 * self.agitacao + if self.fluxo > 0 { 0.02 } else { 0.0 })
        };
        let (esq, larg) = (limites.x0 - 4.0, limites.largura() + 8.0);
        let inclina = s * 0.06 * self.agitacao * sin(t * 7.0);
        let (cor, cor2) = self.cores();
        let claro = self.tema.claro;
        let sentido = if self.fluxo < 0 { -0.6 } else { 1.0 };
        p.guardado(|p| {
            p.recortar(corpo);
            if self.nivel > 0.0 {
                for camada in 0..2 {
                    let mut o = Caminho::novo(esq, base + s);
                    for i in 0..41 {
                        let n = i as f32;
                        let fase = n / 6.5 + t * if camada == 0 { 2.1 } else { 3.0 } * sentido + camada as f32 * 2.2;
                        o.linha(esq + larg * n / 40.0, y + onda * sin(fase) + inclina * (n / 20.0 - 1.0));
                    }
                    o.linha(esq + larg, base + s);
                    o.fechar();
                    let a = match (claro, camada) {
                        (true, 0) => 0x33,
                        (true, _) => 0x80,
                        (false, 0) => 0x55,
                        _ => 0xE0,
                    };
                    p.degrade(o.fim(), (limites.x0, limites.y0), (limites.x1, base),
                        &[(0.0, cor.alfa(a)), (1.0, cor2.alfa(a))]);
                }
            }
            if self.fluxo > 0 {
                for i in 0..3 {
                    let v = resto(t * 0.6 + i as f32 / 3.0, 1.0);
                    let yy = y - (y - limites.y0) * v;
                    let pts: Vec<Ponto> = (0..31).map(|k| {
                        let k = k as f32;
                        (esq + larg * k / 30.0, yy + onda * sin(k / 5.0 + t * 3.0 + i as f32))
                    }).collect();
                    p.riscar(poligono(&pts, false), cor.v(0.55 * (1.0 - v)), s * 0.03);
                }
                for i in 0..9 {
                    let n = i as f32;
                    let v = resto(t * (0.22 + n * 0.025) + n * 0.37, 1.0);
                    p.circulo(branco(0.55 * (1.0 - v)), cx + s * 0.66 * sin(n * 2.4) + s * 0.03 * sin(t * 3.0 + n),
                        base - (base - y) * v, s * (0.016 + 0.01 * (i % 3) as f32));
                }
                if self.estilo == PILHA {
                    for i in 0..4 {
                        let h = base - (base - y) * resto(t * 0.5 + i as f32 * 0.25, 1.0);
                        p.retangulo(branco(0.18), limites.x0, h - s * 0.05, limites.x1, h);
                    }
                }
            }
            let reflexo = if claro { argb(0x1A263066) } else { argb(0x40FFFFFF) };
            p.arco(reflexo, s * 0.04, (cx - s * 0.74, cy - s * 0.70, cx + s * 0.74, cy + s * 0.78), 200.0,
                40.0 + 4.0 * sin(t));
        });
    }

    fn conteudo(&self, p: &mut Tela, q: Q) {
        let Q { t, cx, cy, s, .. } = q;
        let tinta = if self.tema.claro { self.tema.branco } else { BRANCA };
        let e = self.estilo;
        let numero = if self.valido { format!("{}%", self.nivel.round_ties_even()) } else { "--".into() };
        p.escrever_no_meio(&numero, cx, cy + s * NUMERO[e], s * LETRA[e], Peso::Negrito, tinta);
        let y = cy + s * ROSTO[e];
        self.rosto(p, t, tinta, cx, y, s * CARA[e]);
        if e == GATINHO {
            let by = y + s * 0.08;
            for lado in [-1.0f32, 1.0] {
                for k in 0..2 {
                    let k = k as f32;
                    let mexe = s * 0.03 * sin(t * 5.0 + k * 1.5 + lado);
                    p.linha(tinta, s * 0.022, cx + lado * s * 0.47, by + k * s * 0.08,
                        cx + lado * s * 0.70, by - s * 0.03 + k * s * 0.15 + mexe);
                }
            }
        }
    }

    fn rosto(&self, p: &mut Tela, t: f32, tinta: Cor, x0: f32, y0: f32, base: f32) {
        let (olho_x, u) = (base * 0.24, base * 0.052);
        let piscando = resto(t, 4.2) < 0.14;
        let humor = self.humor;
        let olhar = if self.andando != 0 {
            u * 0.9 * self.andando as f32 // olha para onde vai
        } else if humor == Humor::Atento {
            u * 0.7 * if sin(t * 1.9) > 0.0 { 1.0 } else { -1.0 }
        } else {
            u * 0.25 * sin(t * 0.8)
        };
        let boca = sin(t * 3.0) * 0.12;
        for lado in [-1.0f32, 1.0] {
            let x = x0 + lado * olho_x;
            if humor == Humor::Dormindo || piscando {
                p.linha(tinta, u * 0.6, x - u, y0, x + u, y0);
            } else if humor == Humor::Carregando {
                p.arco(tinta, u * 0.6, (x - u * 1.2, y0 - u * 0.6, x + u * 1.2, y0 + u * 1.6), 200.0, 140.0);
            } else if self.estilo == ROBO {
                p.redondo(tinta, x + olhar - u, y0 - u, x + olhar + u, y0 + u, u * 0.35);
            } else {
                p.circulo(tinta, x + olhar, y0, u);
            }
            let bx = x + lado * u * 1.4;
            p.oval(self.tema.rosa.alfa(if humor == Humor::Carregando { 0xCC } else { 0x99 }),
                bx - u * 1.2, y0 + u * 1.4, bx + u * 1.2, y0 + u * 2.8);
        }
        let by = y0 + u * 1.5;
        let c = match humor {
            Humor::Preocupado => {
                let mut c = Caminho::novo(x0 - u * 1.5, by + u);
                c.quad(x0, by - u * (0.6 + boca * 3.0), x0 + u * 1.5, by + u);
                c.fim()
            }
            Humor::Atento => {
                let mut c = Caminho::novo(x0 - u, by + u * 0.4);
                c.linha(x0 + u, by + u * 0.4);
                c.fim()
            }
            Humor::Dormindo => tiny_skia::PathBuilder::from_circle(x0, by + u * 0.5, u * (0.55 + 0.12 * sin(t * 1.3))),
            _ => {
                let abre = if humor == Humor::Carregando { boca * 4.0 } else { 0.0 };
                let mut c = Caminho::novo(x0 - u * 1.5, by - u * 0.1);
                c.quad(x0, by + u * (1.9 + abre), x0 + u * 1.5, by - u * 0.1);
                c.fim()
            }
        };
        p.riscar(c, tinta, u * 0.6);
        if humor == Humor::Dormindo {
            for i in 0..3 {
                let v = resto(t * 0.4 + i as f32 / 3.0, 1.0);
                p.escrever("z", x0 + olho_x + u * (2.5 + 4.0 * v), y0 - u * (0.5 + 6.0 * v), u * (1.8 + 1.8 * v),
                    Peso::Medio, self.tema.suave.v(sin(v * PI)));
            }
        }
        if humor == Humor::Preocupado {
            let v = resto(t * 0.7, 1.0);
            let (x, y) = (x0 + olho_x + u * 3.6, y0 - u * 2.5 + u * 4.0 * v);
            let mut g = Caminho::novo(x, y - u * 1.6);
            g.quad(x + u * 1.2, y + u * 0.6, x, y + u * 0.8);
            g.quad(x - u * 1.2, y + u * 0.6, x, y - u * 1.6);
            p.encher(g.fim(), self.tema.azul.v(1.0 - v * v));
        }
    }

    /// O efeito que só esse bichinho tem. `v` vai de 0 a 1.
    fn efeito(&self, p: &mut Tela, frente: bool, v: f32, q: Q, corpo: Option<(&Path, Caixa)>) {
        let Q { t: _, cx, cy, s, .. } = q;
        let (e, forca) = (self.estilo, sin(v * PI));
        let (cor, outra) = self.cores();
        let tema = self.tema;
        let ouro = tema.amarelo;
        match e {
            BOLHA if frente => {
                for i in 0..14 {
                    let n = i as f32;
                    let f = v * 1.7 - n * 0.05;
                    if !(f > 0.0 && f < 1.0) {
                        continue;
                    }
                    let ang = n * 2.399;
                    let x = cx + s * (0.4 + 0.9 * f) * cos(ang);
                    let y = cy + s * (0.3 + 0.5 * f) * sin(ang) - s * 0.6 * f;
                    let r = s * (0.07 + 0.05 * (i % 3) as f32);
                    if f < 0.82 {
                        p.circulo(outra.v(0.22), x, y, r);
                        p.riscar(tiny_skia::PathBuilder::from_circle(x, y, r), cor.v(0.95), s * 0.028);
                        p.circulo(branco(0.9), x - r * 0.35, y - r * 0.35, r * 0.18);
                    } else {
                        let a = (f - 0.82) / 0.18; // estoura
                        for k in 0..6 {
                            let g = k as f32 * PI / 3.0;
                            p.linha(cor.v(1.0 - a), s * 0.025, x + r * (1.0 + a) * cos(g), y + r * (1.0 + a) * sin(g),
                                x + r * (1.5 + a) * cos(g), y + r * (1.5 + a) * sin(g));
                        }
                    }
                }
            }
            QUADRADINHO if frente && v > 0.55 => {
                let f = (v - 0.55) / 0.45;
                let cores = [cor, outra, ouro, tema.rosa, tema.lilas];
                for i in 0..22 {
                    let n = i as f32;
                    let ang = n * 2.399;
                    let longe = s * (0.7 + 0.8 * f) * (0.7 + 0.3 * ((i * 7) % 5) as f32 / 4.0);
                    p.guardado(|p| {
                        p.mover(cx + longe * cos(ang), cy + longe * sin(ang) * 0.8 + s * 0.5 * f * f);
                        p.girar(n * 37.0 + f * 420.0);
                        p.retangulo(cores[i % 5].v(1.0 - f * f), -s * 0.05, -s * 0.025, s * 0.05, s * 0.025);
                    });
                }
            }
            PILHA if frente => {
                let quadro = (v * 40.0) as i32;
                for k in 0..4 {
                    let kf = k as f32;
                    let base = kf * PI / 2.0 + 0.6 + v * 2.0;
                    let pts: Vec<Ponto> = (0..6).map(|i| {
                        let i = i as f32;
                        let longe = s * (0.92 + i * 0.11);
                        let g = base + 0.22 * sin(quadro as f32 * 7.3 + kf * 3.0 + i * 2.1);
                        (cx + longe * cos(g), cy + longe * sin(g))
                    }).collect();
                    p.riscar(poligono(&pts, false), cor.v(0.45 * forca), s * 0.1);
                    let claro = if (quadro + k) % 3 != 0 { forca } else { 0.25 * forca };
                    p.riscar(poligono(&pts, false), branco(claro), s * 0.032);
                }
            }
            GATINHO if frente => {
                for i in 0..3 {
                    let g = v * 5.0 + i as f32 * 2.1;
                    let (x, y) = (cx + s * 1.3 * cos(g), cy + s * 0.75 * sin(g));
                    let lado = if sin(g) < 0.0 { -1.0 } else { 1.0 };
                    let tom = if i % 2 != 0 { outra } else { tema.azul }.v(forca);
                    p.oval(tom, x - s * 0.14, y - s * 0.075, x + s * 0.14, y + s * 0.075);
                    p.encher(poligono(&[(x + lado * s * 0.11, y), (x + lado * s * 0.25, y - s * 0.09),
                        (x + lado * s * 0.25, y + s * 0.09)], true), tom);
                    p.circulo(branco(forca), x - lado * s * 0.07, y - s * 0.015, s * 0.02);
                }
                p.escrever_no_meio("miau!", cx + s * 0.75, cy - s * (0.95 + 0.25 * v), s * 0.26, Peso::Negrito,
                    tema.rosa.v(forca));
            }
            CORACAO if frente => {
                for i in 0..18 {
                    let n = i as f32;
                    let ang = n * 2.399;
                    let f = (v * 1.5 - (i % 3) as f32 * 0.12).min(1.0);
                    if f <= 0.0 {
                        continue;
                    }
                    let longe = s * (0.55 + 1.05 * (1.0 - (1.0 - f) * (1.0 - f)));
                    coracao(p, cx + longe * cos(ang), cy + longe * sin(ang) * 0.85, s * (0.07 + 0.03 * (i % 3) as f32),
                        if i % 2 != 0 { tema.rosa } else { tema.vermelho }.v(1.0 - f * f));
                }
            }
            NUVEM if !frente => {
                let abre = (v * 2.2).min(1.0);
                let apaga = ((1.0 - v) * 4.0).min(1.0);
                let cores = [0xFFFF6F8B, 0xFFFF9466, 0xFFFFC566, 0xFF35E0A1, 0xFF52C7FF, 0xFFA594FF];
                for (i, rgb) in cores.into_iter().enumerate() {
                    let r = s * (1.45 - i as f32 * 0.09);
                    p.arco(argb(rgb).v(apaga), s * 0.09, (cx - r, cy - r * 0.85, cx + r, cy + r * 1.15), 180.0, 180.0 * abre);
                }
            }
            FANTASMA if frente && v > 0.55 => {
                let f = (v - 0.55) / 0.45;
                p.escrever_no_meio("buu!", cx - s * 0.85, cy - s * (0.85 + 0.35 * f), s * (0.24 + 0.14 * f),
                    Peso::Negrito, tema.lilas.v(sin(f * PI)));
            }
            CAFE if frente => {
                let tam = s * (0.18 + 0.28 * v);
                let (ox, oy) = (cx - s * 0.1, cy - s * (0.8 + 0.55 * v));
                let em = |x: f32, y: f32| (ox + tam * x, oy + tam * y);
                let mut c = Caminho::novo(em(0.0, 0.9).0, em(0.0, 0.9).1);
                let ((a, b), (d, f), (g, h)) = (em(-1.5, -0.1), em(-0.65, -1.15), em(0.0, -0.4));
                c.cubica(a, b, d, f, g, h);
                let ((a, b), (d, f), (g, h)) = (em(0.65, -1.15), em(1.5, -0.1), em(0.0, 0.9));
                c.cubica(a, b, d, f, g, h);
                let desenho = c.fim();
                p.riscar(desenho.clone(), tema.suave.v(forca * 0.45), s * 0.13);
                p.riscar(desenho, branco(forca), s * 0.045);
                for i in 0..10 {
                    let n = i as f32;
                    let f = resto(v * 2.0 + n * 0.1, 1.0);
                    let x = cx + s * (-0.6 + 0.12 * n) + s * 0.3 * (n - 4.5) / 5.0 * f;
                    p.circulo(tema.amarelo.v(forca * (1.0 - f)), x, cy - s * (0.55 + 0.9 * f - 1.0 * f * f), s * 0.035);
                }
            }
            ROBO if frente => {
                if let Some((caminho, limites)) = corpo {
                    let h = limites.y0 + limites.altura() * (1.0 - (resto(v * 3.0, 2.0) - 1.0).abs());
                    p.guardado(|p| {
                        p.recortar(caminho);
                        p.retangulo(tema.verde.v(0.25 * forca), limites.x0, h - s * 0.13, limites.x1, h + s * 0.13);
                        p.linha(tema.verde.v(forca), s * 0.035, limites.x0, h, limites.x1, h);
                    });
                }
                for i in 0..10 {
                    let f = resto(v * 1.6 + i as f32 * 0.137, 1.0);
                    let lado = if i % 2 != 0 { -1.0 } else { 1.0 };
                    let digito = if (i + (v * 12.0) as i32) % 2 == 0 { "0" } else { "1" };
                    p.escrever_no_meio(digito, cx + lado * s * (1.12 + 0.1 * (i % 3) as f32), cy + s * (0.9 - 1.9 * f),
                        s * 0.2, Peso::Negrito, tema.verde.v(forca * (1.0 - f * f)));
                }
            }
            PLANETA => {
                let g = v * TAU * 2.0 - PI / 2.0;
                if (sin(g) >= 0.0) != frente {
                    return;
                }
                let em = |a: f32| (cx + s * 1.3 * cos(a), cy + s * 0.55 * sin(a) - s * 0.15);
                for i in 1..9 {
                    // rastro de fogo
                    let n = i as f32;
                    let (x, y) = em(g - n * 0.11);
                    p.circulo(if i < 4 { tema.amarelo } else { tema.vermelho }.v(forca * (1.0 - n / 9.0)), x, y,
                        s * 0.06 * (1.0 - n / 12.0));
                }
                let (x, y) = em(g);
                p.guardado(|p| {
                    p.mover(x, y);
                    p.girar((0.55 * cos(g)).atan2(-1.3 * sin(g)).to_degrees());
                    p.redondo(branco(forca), -s * 0.12, -s * 0.065, s * 0.12, s * 0.065, s * 0.065);
                    p.circulo(tema.azul.v(forca), s * 0.03, 0.0, s * 0.032);
                    for lado in [-1.0f32, 1.0] {
                        p.encher(poligono(&[(-s * 0.1, lado * s * 0.05), (-s * 0.17, lado * s * 0.15),
                            (-s * 0.02, lado * s * 0.06)], true), tema.vermelho.v(forca));
                    }
                });
            }
            LAMPADA if !frente => {
                let alcance = s * 1.7;
                let y = cy - s * 0.15;
                p.brilho(tiny_skia::PathBuilder::from_circle(cx, y, alcance), cx, y, alcance,
                    &[(0.0, ouro.v(0.75 * forca)), (1.0, ouro.v(0.0))]);
                for i in 0..12 {
                    let a = i as f32 * PI / 6.0 + v * 1.5;
                    let longe = s * (1.25 + 0.35 * forca * if i % 2 != 0 { 1.0 } else { 0.6 });
                    p.linha(ouro.v(forca), s * 0.05, cx + s * 1.08 * cos(a), y + s * 1.08 * sin(a),
                        cx + longe * cos(a), y + longe * sin(a));
                }
            }
            LAMPADA => p.escrever_no_meio("!", cx + s * 0.9, cy - s * (0.8 + 0.3 * forca), s * 0.55, Peso::Negrito,
                ouro.v(forca)),
            _ => {}
        }
    }

    /// Detalhes próprios de cada modelo: atrás do corpo ou por cima.
    fn enfeite(&self, p: &mut Tela, frente: bool, q: Q, limites: Option<Caixa>) {
        let Q { t, cx, cy, s, .. } = q;
        let (e, valido, fluxo) = (self.estilo, self.valido, self.fluxo);
        let tema = self.tema;
        let destaque = if valido { self.cores().0 } else { tema.fraco };
        let neutro = tema.tinta.alfa(0x55);
        match e {
            BOLHA if frente => {
                for i in 0..3 {
                    let n = i as f32;
                    let g = t * (0.7 + n * 0.15) + n * 2.1;
                    p.circulo(destaque.v(0.55), cx + s * 1.2 * cos(g), cy + s * 1.1 * sin(g), s * (0.035 + 0.012 * n));
                }
            }
            QUADRADINHO if !frente && !self.solto => {
                let f = resto(t, 2.8);
                let h = if f < 0.55 && self.humor != Humor::Dormindo { sin(f / 0.55 * PI) } else { 0.0 };
                p.oval(tema.tinta.alfa(0x16), cx - s * (0.7 - 0.2 * h), cy + s * (1.12 + 0.09 * h),
                    cx + s * (0.7 - 0.2 * h), cy + s * (1.22 + 0.09 * h));
            }
            PILHA if frente => {
                for i in 0..if fluxo > 0 { 3 } else { 0 } {
                    let v = resto(t * 0.5 + i as f32 / 3.0, 1.0);
                    let x = cx + s * if i == 1 { 1.02 } else { -1.02 } + s * 0.08 * sin(v * 7.0 + i as f32);
                    let (y, m) = (cy + s * (0.7 - 1.5 * v), s * 0.07);
                    let cor = destaque.v(sin(v * PI));
                    p.linha(cor, s * 0.04, x - m, y, x + m, y);
                    p.linha(cor, s * 0.04, x, y - m, x, y + m);
                }
                if valido {
                    p.circulo(destaque.v(0.35 + 0.35 * sin(t * 4.0)), cx, cy - s * 1.2, s * 0.045);
                }
            }
            GATINHO if !frente => {
                let bal = sin(t * if self.humor == Humor::Dormindo { 0.8 } else { 2.4 });
                let mut c = Caminho::novo(cx + s * 0.55, cy + s * 0.78);
                c.cubica(cx + s * 1.30, cy + s * 1.02, cx + s * (1.45 + 0.10 * bal), cy + s * 0.45,
                    cx + s * (1.22 + 0.22 * bal), cy + s * (0.12 - 0.08 * bal));
                p.riscar(c.fim(), destaque.v(0.9), s * 0.13);
            }
            CORACAO if frente && valido => {
                for i in 0..5 {
                    let n = i as f32;
                    let v = resto(t * if fluxo > 0 { 0.55 } else { 0.28 } + n * 0.23, 1.0);
                    let lado = if i % 2 == 0 { -1.0 } else { 1.0 };
                    coracao(p, cx + lado * s * (1.05 + 0.18 * sin(v * 6.0 + n)), cy + s * (0.75 - 1.7 * v),
                        s * (0.055 + 0.015 * (i % 3) as f32),
                        if i % 2 == 0 { tema.rosa } else { destaque }.v(sin(v * PI)));
                }
            }
            NUVEM => {
                if !frente {
                    if fluxo < 0 || (self.humor == Humor::Preocupado && fluxo <= 0) {
                        for i in 0..6 {
                            let v = resto(t * 0.9 + i as f32 * 0.41, 1.0);
                            let (x, y) = (cx + s * (-0.75 + 0.3 * i as f32), cy + s * (0.7 + 0.55 * v));
                            p.linha(tema.azul.v(1.0 - v), s * 0.04, x, y, x - s * 0.03, y + s * 0.10);
                        }
                    }
                    for i in 0..2 {
                        let n = i as f32;
                        let v = resto(t * 0.09 + n * 0.5, 1.0);
                        let (x, y) = (cx + s * (-1.5 + 3.0 * v), cy - s * (0.82 - n * 0.3));
                        let cor = tema.tinta.alfa((34.0 * sin(v * PI)).round().max(0.0) as u8);
                        p.circulo(cor, x, y, s * 0.11);
                        p.circulo(cor, x + s * 0.13, y + s * 0.02, s * 0.08);
                        p.circulo(cor, x - s * 0.12, y + s * 0.03, s * 0.07);
                    }
                } else if fluxo > 0 && resto(t, 1.3) < 0.3 {
                    raio(p, cx - s * 0.5, cy + s * 1.0, s * 0.2, tema.amarelo);
                    raio(p, cx + s * 0.55, cy + s * 0.98, s * 0.15, tema.amarelo.v(0.8));
                }
            }
            FANTASMA if !frente => {
                for lado in [-1.0f32, 1.0] {
                    let aceno = sin(t * 3.0 + lado) * 0.16;
                    p.linha(destaque.v(0.9), s * 0.14, cx + lado * s * 0.9, cy + s * 0.28,
                        cx + lado * s * 1.22, cy + s * (0.16 - aceno));
                }
                let m = 0.55 - 0.08 * sin(t * 2.0);
                if !self.solto {
                    p.oval(tema.tinta.alfa(0x14), cx - s * m, cy + s * 1.22, cx + s * m, cy + s * 1.31);
                }
            }
            CAFE => {
                if !frente {
                    p.arco(destaque, s * 0.11, (cx + s * 0.52, cy - s * 0.30, cx + s * 1.12, cy + s * 0.42), -105.0, 210.0);
                    p.linha(neutro, s * 0.08, cx - s * 0.98, cy + s * 1.16, cx + s * 0.78, cy + s * 1.16);
                } else if valido {
                    for i in -1i32..2 {
                        let n = i as f32;
                        let v = resto(t * 0.45 + (n + 1.0) * 0.31, 1.0);
                        let (x, y) = (cx + s * (-0.10 + n * 0.32), cy - s * (0.74 + 0.28 * v));
                        let fase = t * 3.0 + n * 1.7;
                        let mut c = Caminho::novo(x, y);
                        c.cubica(x + s * 0.10 * sin(fase), y - s * 0.12, x - s * 0.10 * sin(fase), y - s * 0.22,
                            x + s * 0.04 * sin(fase), y - s * 0.34);
                        p.riscar(c.fim(), tema.suave.v(0.8 * sin(v * PI)), s * 0.045);
                    }
                    if let (true, Some(limites)) = (fluxo > 0, limites) {
                        // café sendo servido
                        let fundo = limites.y1 - limites.altura() * self.nivel / 100.0;
                        let fim = (cy - s * 0.3).min(fundo);
                        let (bx, by) = (cx - s * 0.78, cy - s * 1.04);
                        let mut c = Caminho::novo(bx, by);
                        for i in 1..15 {
                            let f = i as f32 / 14.0;
                            c.linha(bx + s * 0.20 * (f * 2.5).min(1.0) + s * 0.025 * sin(f * 14.0 - t * 14.0) * f,
                                by + (fim - by) * f);
                        }
                        p.riscar(c.fim(), destaque.v(0.85), s * (0.065 + 0.012 * sin(t * 25.0)));
                        p.guardado(|p| {
                            p.mover(bx, by);
                            p.girar(28.0 + 3.0 * sin(t * 3.0));
                            p.mover(-bx, -by);
                            p.redondo(neutro, bx - s * 0.42, by - s * 0.13, bx - s * 0.08, by + s * 0.10, s * 0.09);
                            p.linha(neutro, s * 0.06, bx - s * 0.10, by + s * 0.02, bx, by);
                        });
                        for i in 0..3 {
                            let v = resto(t * 1.8 + i as f32 / 3.0, 1.0);
                            p.circulo(destaque.v(1.0 - v), cx - s * 0.58 + s * 0.22 * (i as f32 - 1.0) * v,
                                fim - s * 0.12 * sin(v * PI), s * 0.03);
                        }
                    }
                }
            }
            ROBO => {
                if !frente {
                    for lado in [-1.0f32, 1.0] {
                        p.redondo(neutro, cx + lado * s * 1.07 - s * 0.09, cy - s * 0.12,
                            cx + lado * s * 1.07 + s * 0.09, cy + s * 0.42, s * 0.07);
                        let acesa = valido && ((t * 3.0) as i32 + i32::from(lado > 0.0)) % 2 == 0;
                        p.circulo(if acesa { destaque } else { neutro }, cx + lado * s * 1.07, cy + s * 0.15, s * 0.045);
                    }
                    let mexe = if self.humor == Humor::Dormindo { 0.0 } else { 1.0 };
                    let ponta = cx + s * 0.07 * sin(t * 5.0) * mexe;
                    p.linha(neutro, s * 0.06, cx, cy - s * 0.80, ponta, cy - s * 1.04);
                    p.circulo(destaque.v(0.25), ponta, cy - s * 1.06, s * (0.17 + 0.03 * sin(t * 6.0)));
                    p.circulo(destaque, ponta, cy - s * 1.06, s * 0.095);
                } else if valido {
                    for i in 0..2 {
                        let v = resto(t * 0.8 + i as f32 * 0.5, 1.0);
                        let m = s * (0.2 + 0.3 * v);
                        let r = (cx - m, cy - s * 1.06 - m, cx + m, cy - s * 1.06 + m);
                        p.arco(destaque.v(1.0 - v), s * 0.035, r, -35.0, 50.0);
                        p.arco(destaque.v(1.0 - v), s * 0.035, r, 165.0, 50.0);
                    }
                }
            }
            PLANETA => {
                p.guardado(|p| {
                    p.mover(cx, cy + s * 0.50);
                    p.girar(-14.0);
                    p.mover(-cx, -(cy + s * 0.50));
                    p.arco(tema.lilas.alfa(if frente { 0xFF } else { 0x88 }), s * 0.065,
                        (cx - s * 1.14, cy + s * 0.27, cx + s * 1.14, cy + s * 0.73), if frente { 0.0 } else { 180.0 }, 180.0);
                    let g = t * 1.3; // a lua passa por trás e pela frente
                    if (sin(g) >= 0.0) == frente {
                        p.circulo(tema.amarelo, cx + s * 1.14 * cos(g), cy + s * 0.50 + s * 0.23 * sin(g), s * 0.085);
                    }
                });
                if frente {
                    for (i, (ex, ey)) in [(-1.02, -0.72), (0.98, -0.86), (1.06, 0.06), (-0.90, 0.98)].into_iter().enumerate() {
                        brilhinho(p, cx + s * ex, cy + s * ey, s * 0.085 * (0.6 + 0.4 * sin(t * 3.0 + i as f32 * 2.0)),
                            tema.amarelo);
                    }
                    let v = resto(t, 3.5) / 0.8;
                    if v < 1.0 {
                        let (x, y) = (cx - s * 1.4 + s * 0.9 * v, cy - s * 1.1 + s * 0.35 * v);
                        p.linha(tema.amarelo.v(1.0 - v), s * 0.03, x, y, x - s * 0.25, y - s * 0.10);
                    }
                }
            }
            LAMPADA => {
                if !frente {
                    p.linha(neutro, s * 0.085, cx - s * 0.30, cy + s * 1.04, cx + s * 0.30, cy + s * 1.04);
                    p.linha(neutro, s * 0.085, cx - s * 0.20, cy + s * 1.18, cx + s * 0.20, cy + s * 1.18);
                    if valido {
                        for i in 0..6 {
                            let n = i as f32;
                            let brilho = 0.5 + 0.5 * sin(t * if fluxo > 0 { 7.0 } else { 2.5 } - n * 1.05);
                            let g = (-170.0 + n * 32.0f32).to_radians();
                            let (ox, oy, longe) = (cos(g), sin(g), 1.26 + 0.10 * brilho);
                            p.linha(tema.amarelo.v(0.25 + 0.75 * brilho), s * 0.06,
                                cx + ox * s * 1.13, cy - s * 0.14 + oy * s * 1.05,
                                cx + ox * s * longe, cy - s * 0.14 + oy * s * (longe - 0.1));
                        }
                    }
                } else if fluxo > 0 {
                    let mut c = Caminho::novo(cx - s * 0.28, cy + s * 0.72);
                    for i in 1..7 {
                        let n = i as f32;
                        c.linha(cx - s * 0.28 + s * 0.56 * n / 6.0,
                            cy + s * (0.66 + if i % 2 == 0 { 0.06 } else { -0.06 } * sin(t * 30.0 + n)));
                    }
                    p.riscar(c.fim(), tema.amarelo.v(0.9), s * 0.03);
                }
            }
            _ => {}
        }
    }
}
