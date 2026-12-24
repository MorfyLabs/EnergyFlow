//! Decide pela tensão se está carregando ou descarregando (mesma conta do Detector.java).
//! Só muda de estado com uma variação que se mantém: picos curtos são ignorados.

pub const DESCARREGANDO: i8 = -1;
pub const INDEFINIDO: i8 = 0;
pub const CARREGANDO: i8 = 1;

const BLOCOS: i64 = 10; // tendência lenta: 10 blocos de 1 minuto
const CURVA_V: [f64; 9] = [3.30, 3.50, 3.60, 3.70, 3.80, 3.90, 4.00, 4.10, 12.41 / 3.0];
const CURVA_P: [f64; 9] = [0.0, 6.0, 12.0, 25.0, 45.0, 65.0, 80.0, 90.0, 100.0];

/// Curva Li-ion 3S; 12,41 V no pack = 100%.
pub fn porcentagem(pack: f64) -> i32 {
    let c = pack / 3.0;
    if c <= CURVA_V[0] {
        return 0;
    }
    for i in 1..CURVA_V.len() {
        if c <= CURVA_V[i] {
            let (v0, v1, p0, p1) = (CURVA_V[i - 1], CURVA_V[i], CURVA_P[i - 1], CURVA_P[i]);
            return (p0 + (p1 - p0) * (c - v0) / (v1 - v0) + 0.5) as i32;
        }
    }
    100
}

fn mediana(mut v: Vec<i64>) -> i64 {
    if v.is_empty() {
        return 0;
    }
    v.sort_unstable();
    v[v.len() / 2]
}

fn fracao_acima(v: &[i64], limite: i64) -> f64 {
    v.iter().filter(|&&x| x > limite).count() as f64 / v.len() as f64
}

#[derive(Default)]
pub struct Detector {
    leituras: std::collections::VecDeque<(i64, i64)>, // (hora em ms, milivolts)
    pub modo: i8,
    pub cheia: bool,
    base: i64,
}

impl Detector {
    pub fn adicionar(&mut self, agora: i64, volts: f64) {
        // Depois de um minuto sem leitura, começa de novo
        if self.leituras.back().is_some_and(|u| agora - u.0 > 60000) {
            *self = Detector::default();
        }
        self.leituras.push_back((agora, (volts * 1000.0 + 0.5) as i64));
        while agora - self.leituras[0].0 > BLOCOS * 60000 {
            self.leituras.pop_front();
        }

        let recente = self.janela(agora, -1, 60000);
        let antes = self.janela(agora, 60000, 180000);
        let mut degrau = false;
        if recente.len() >= 20 && antes.len() >= 40 {
            let (a, r) = (mediana(antes), mediana(recente.clone()));
            // Exige que quase todo o último minuto esteja acima (ou abaixo)
            if r - a > 100 && fracao_acima(&recente, a + 70) >= 0.9 {
                (self.modo, self.base, degrau) = (CARREGANDO, a, true);
            } else if a - r > 100 && 1.0 - fracao_acima(&recente, a - 70) >= 0.9 {
                (self.modo, self.base, degrau) = (DESCARREGANDO, a, true);
            }
        }
        if !degrau {
            self.tendencia_lenta(agora);
            // A tensão voltou ao ponto de partida: não era mudança de verdade
            if recente.len() >= 20 {
                let r = mediana(recente.clone());
                if self.modo == CARREGANDO && r < self.base + 40 {
                    self.modo = INDEFINIDO;
                }
                if self.modo == DESCARREGANDO && r > self.base - 40 {
                    self.modo = INDEFINIDO;
                }
            }
        }
        let curta = mediana(self.janela(agora, -1, 30000));
        if self.modo == DESCARREGANDO || curta < 12300 {
            self.cheia = false;
        } else if curta >= 12410 && recente.len() >= 20 {
            self.cheia = true;
        }
    }

    fn tendencia_lenta(&mut self, agora: i64) {
        let mut m = [0i64; BLOCOS as usize];
        for i in 0..BLOCOS {
            let bloco = self.janela(agora, if i == 0 { -1 } else { i * 60000 }, (i + 1) * 60000);
            if bloco.len() < 10 {
                return;
            }
            m[(BLOCOS - 1 - i) as usize] = mediana(bloco);
        }
        let sobe = m.windows(2).all(|p| p[1] >= p[0] - 10);
        let desce = m.windows(2).all(|p| p[1] <= p[0] + 10);
        let dif = (m[9] + m[8] + m[7] - m[0] - m[1] - m[2]) / 3;
        if self.modo == CARREGANDO && dif < 10 {
            self.modo = INDEFINIDO;
        }
        let meio = (m[4] + m[5] + m[6]) / 3 - (m[0] + m[1] + m[2]) / 3;
        // a divisão por 4 arredonda para baixo, como no Python
        let gradual = dif != 0
            && meio.signum() == dif.signum()
            && dif.abs() / 4 <= meio.abs()
            && meio.abs() <= dif.abs() * 3 / 4;
        if gradual && sobe && dif >= 35 && m[9] - m[0] >= 50 {
            (self.modo, self.base) = (CARREGANDO, m[0]);
        } else if gradual && desce && dif <= -35 && m[0] - m[9] >= 50 {
            (self.modo, self.base) = (DESCARREGANDO, m[0]);
        }
    }

    /// Leituras com idade maior que `de` e até `ate` milissegundos.
    fn janela(&self, agora: i64, de: i64, ate: i64) -> Vec<i64> {
        self.leituras.iter().filter(|(t, _)| de < agora - t && agora - t <= ate).map(|l| l.1).collect()
    }
}
