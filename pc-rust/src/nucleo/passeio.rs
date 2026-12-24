//! Por onde o mascote solto anda e quando ele se esconde. Só contas, sem Windows.

use std::collections::{HashMap, HashSet};

/// Uma tela: canto, largura e altura.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub l: f64,
    pub a: f64,
}

impl Area {
    /// O ponto mais perto de (x, y) em que o mascote cabe inteiro na área.
    pub fn dentro(&self, x: f64, y: f64, meia_l: f64, meia_a: f64) -> (f64, f64) {
        (x.max(self.x + meia_l).min((self.x + meia_l).max(self.x + self.l - meia_l)),
         y.max(self.y + meia_a).min((self.y + meia_a).max(self.y + self.a - meia_a)))
    }

    pub fn contem(&self, x: f64, y: f64) -> bool {
        self.x <= x && x < self.x + self.l && self.y <= y && y < self.y + self.a
    }
}

/// A tela onde está o ponto; se nenhuma (monitor desligado), a mais próxima.
pub fn area_de(areas: &[Area], x: f64, y: f64) -> Area {
    let longe = |a: &Area| (x - a.x - a.l / 2.0).hypot(y - a.y - a.a / 2.0);
    *areas.iter().find(|a| a.contem(x, y))
        .unwrap_or_else(|| areas.iter().min_by(|a, b| longe(a).total_cmp(&longe(b))).expect("sem telas"))
}

const VELOCIDADE: f64 = 70.0; // pixels por segundo

pub struct Passeio {
    pub x: f64,
    pub y: f64,
    pub meia_l: f64,
    pub meia_a: f64,
    pub destino: Option<(f64, f64)>,
    pub descanso: f64,
    pub parado: bool,   // "ficar parado aqui"
    pub seguindo: bool, // "seguir o mouse"
    pub arrastando: bool,
    pub direcao: i8, // -1 esquerda, 1 direita, 0 parado
    ritmo: f64,      // velocidade atual: parte devagar e freia ao chegar
    semente: u64,
}

impl Passeio {
    pub fn novo(x: f64, y: f64, meia_l: f64, meia_a: f64, semente: u64) -> Passeio {
        Passeio { x, y, meia_l, meia_a, destino: None, descanso: 2.0, parado: false, seguindo: false,
            arrastando: false, direcao: 0, ritmo: 0.0, semente: semente | 1 }
    }

    /// Número entre 0 e 1.
    fn sorte(&mut self) -> f64 {
        self.semente ^= self.semente << 13;
        self.semente ^= self.semente >> 7;
        self.semente ^= self.semente << 17;
        (self.semente >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn pegar(&mut self) {
        (self.arrastando, self.destino, self.direcao, self.ritmo) = (true, None, 0, 0.0);
    }

    /// Levado pelo mouse.
    pub fn mover(&mut self, x: f64, y: f64) {
        (self.x, self.y) = (x, y);
    }

    pub fn soltar(&mut self, areas: &[Area]) {
        self.arrastando = false;
        self.prender(areas);
        self.descanso = 8.0; // fica um pouco onde foi colocado
    }

    pub fn prender(&mut self, areas: &[Area]) {
        if !areas.is_empty() {
            (self.x, self.y) = area_de(areas, self.x, self.y).dentro(self.x, self.y, self.meia_l, self.meia_a);
        }
    }

    /// Anda um pouco; devolve `true` enquanto está em movimento.
    pub fn passo(&mut self, dt: f64, areas: &[Area], pode_andar: bool, mouse: Option<(f64, f64)>) -> bool {
        self.direcao = 0;
        if self.arrastando || areas.is_empty() {
            return false;
        }
        let antes = (self.x, self.y);
        self.prender(areas);
        if !pode_andar {
            self.destino = None;
            return antes != (self.x, self.y);
        }
        let mut velocidade = VELOCIDADE;
        match mouse {
            Some(m) if self.seguindo => {
                // para um pouco antes do ponteiro, para não ficar embaixo dele
                if (self.x - m.0).hypot(self.y - m.1) <= self.meia_l * 1.6 {
                    return false;
                }
                (self.destino, velocidade) = (Some(m), velocidade * 3.0);
            }
            _ if self.parado => {
                self.destino = None;
                return false;
            }
            _ if self.destino.is_none() => {
                self.descanso -= dt;
                if self.descanso > 0.0 {
                    return false;
                }
                self.destino = Some(self.sortear(areas));
            }
            _ => {}
        }
        let (tx, ty) = self.destino.expect("há destino");
        let (dx, dy) = (tx - self.x, ty - self.y);
        let distancia = dx.hypot(dy);
        let alvo = velocidade.min((velocidade * 0.15).max(distancia * 2.0)); // freia perto
        self.ritmo += (alvo - self.ritmo) * (1.0 - (-dt * 5.0).exp());
        let passo = self.ritmo * dt;
        if distancia <= passo.max(0.5) {
            self.ritmo = 0.0;
            (self.x, self.y, self.destino) = (tx, ty, None);
            self.descanso = 1.5 + 4.5 * self.sorte();
            return true;
        }
        self.x += dx / distancia * passo;
        self.y += dy / distancia * passo;
        self.direcao = if dx > 0.0 { 1 } else { -1 };
        true
    }

    /// Quase sempre de um lado para o outro; às vezes muda de altura ou de tela.
    fn sortear(&mut self, areas: &[Area]) -> (f64, f64) {
        let mut tela = area_de(areas, self.x, self.y);
        if areas.len() > 1 && self.sorte() < 0.15 {
            tela = areas[(self.sorte() * areas.len() as f64) as usize % areas.len()];
        }
        let mut y = self.y;
        if self.sorte() < 0.35 || !tela.contem(self.x, self.y) {
            y = tela.y + tela.a * self.sorte();
        }
        let x = tela.x + tela.l * self.sorte();
        tela.dentro(x, y, self.meia_l, self.meia_a)
    }
}

/// Uma janela do Windows, em pixels físicos.
#[derive(Clone, Debug)]
pub struct Janela {
    pub monitor: (i32, i32), // canto do monitor onde ela está
    pub cobre: bool,         // ocupa o monitor inteiro (com a barra de tarefas)
    pub classe: String,
    pub visivel: bool,
}

/// A área de trabalho (inclusive depois de Win+D).
pub const AREA_DE_TRABALHO: [&str; 2] = ["Progman", "WorkerW"];

/// Telas do próprio Windows que cobrem tudo e não são jogo (área de trabalho, Iniciar, Alt+Tab).
pub const SISTEMA: [&str; 5] = ["Progman", "WorkerW", "Windows.UI.Core.CoreWindow",
    "XamlExplorerHostIslandWindow", "MultitaskingViewFrame"];

/// Monitores com jogo (ou vídeo) em tela cheia. `conhecidas` guarda as janelas já vistas em
/// tela cheia: um jogo continua valendo depois que você clica em outro monitor.
pub fn tela_cheia(foco: Option<&Janela>, d3d: bool, conhecidas: &HashMap<isize, Janela>) -> HashSet<(i32, i32)> {
    let mut ocupados: HashSet<(i32, i32)> =
        conhecidas.values().filter(|j| j.visivel && j.cobre).map(|j| j.monitor).collect();
    if let Some(f) = foco.filter(|f| !SISTEMA.contains(&f.classe.as_str())) {
        if f.cobre || d3d {
            ocupados.insert(f.monitor);
        } else {
            ocupados.remove(&f.monitor); // você trocou de programa nesse monitor
        }
    }
    ocupados
}
