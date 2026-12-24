//! Gráfico de tensão ou carga, com as quedas marcadas. Roda zoom, arrasta e mostra o valor.

use crate::desenho::tela::{largura_texto, poligono, Peso, Tela};
use crate::desenho::tema::Tema;
use crate::nucleo::banco::{Banco, Ponto};
use crate::nucleo::detector::porcentagem;
use crate::nucleo::{eixo, eventos};

use super::{fuso, hora, ret, suavizar, Ret};

pub const PERIODOS: [(&str, i64); 5] = [("1 hora", 3600), ("24 horas", eixo::DIA), ("7 dias", 7 * eixo::DIA),
    ("30 dias", 30 * eixo::DIA), ("Tudo", 0)];

pub struct Grafico {
    pub periodo: i64,
    pub carga: bool,
    pub navegavel: bool,
    pub inicio: i64,
    pub duracao: i64,
    fixo: bool, // o usuário moveu: não acompanha mais o agora
    pub pontos: Vec<Ponto>,
    pub faixas: Vec<(i64, i64)>,
    primeiro: Option<i64>,
    grupo: i64,
    revelado: f64, // quando começou a aparecer
    area: Ret,
    mouse: Option<f32>,
    moveu: Option<f64>,
}

fn br(texto: String) -> String {
    texto.replace('.', ",")
}

impl Grafico {
    pub fn novo(periodo: i64, navegavel: bool) -> Grafico {
        Grafico { periodo, carga: false, navegavel, inicio: 0, duracao: periodo.max(3600), fixo: false,
            pontos: Vec::new(), faixas: Vec::new(), primeiro: None, grupo: 60, revelado: -10.0,
            area: Ret::default(), mouse: None, moveu: None }
    }

    pub fn periodo_novo(&mut self, periodo: i64, relogio: f64) {
        (self.periodo, self.fixo) = (periodo, false);
        self.revelar(relogio);
    }

    pub fn revelar(&mut self, relogio: f64) {
        self.revelado = relogio;
    }

    pub fn carregar(&mut self, banco: &Banco, na_bateria: bool, agora: i64) {
        self.primeiro = banco.primeiro(0).unwrap_or(None);
        if !self.fixo {
            if self.periodo > 0 {
                let de = banco.primeiro(agora - self.periodo).unwrap_or(None);
                self.duracao = eixo::ajustar(self.periodo, de, agora);
            } else {
                self.duracao = self.primeiro.map_or(3600, |p| (agora - p).max(eixo::MENOR_JANELA));
            }
            self.inicio = agora - self.duracao;
        }
        let fim = self.inicio + self.duracao;
        self.grupo = eixo::grupo(self.duracao, 360);
        let folga = if self.navegavel { self.duracao } else { self.grupo };
        self.pontos = banco.agrupado(self.inicio - folga, fim + 1 + folga, self.grupo, fuso()).unwrap_or_default();
        let lista = banco.eventos_desde(self.inicio - 7 * eixo::DIA).unwrap_or_default();
        self.faixas = eventos::na_bateria(&lista, agora, na_bateria);
    }

    pub fn visiveis(&self) -> impl Iterator<Item = &Ponto> {
        let fim = self.inicio + self.duracao;
        self.pontos.iter().filter(move |p| self.inicio - self.grupo <= p.t && p.t <= fim)
    }

    fn valor(&self, mv: i64) -> f64 {
        if self.carga { porcentagem(mv as f64 / 1000.0) as f64 } else { mv as f64 / 1000.0 }
    }

    fn texto(&self, v: f64) -> String {
        if self.carga { format!("{v:.0}%") } else { br(format!("{v:.2}")) + " V" }
    }

    /// O mouse passou; `true` se o marcador precisa ser redesenhado.
    pub fn passar(&mut self, x: f32, y: f32) -> bool {
        let novo = ret(self.area.x, self.area.y, self.area.l, self.area.a).contem(x, y).then_some(x);
        let mudou = novo != self.mouse;
        self.mouse = novo;
        mudou
    }

    fn mover_para(&mut self, inicio: i64, duracao: i64, relogio: f64) {
        let agora = chrono::Utc::now().timestamp();
        (self.inicio, self.duracao) = eixo::limitar(inicio, duracao, self.primeiro, agora);
        self.fixo = true;
        self.moveu = Some(relogio);
    }

    pub fn arrastar(&mut self, dx: f32, inicio: i64, relogio: f64) {
        let d = (dx / self.area.l.max(1.0)) as f64 * self.duracao as f64;
        self.mover_para((inicio as f64 - d) as i64, self.duracao, relogio);
    }

    /// Zoom que mantém parado o instante embaixo do mouse.
    pub fn zoom(&mut self, x: f32, aproximar: bool, relogio: f64) {
        let f = ((x - self.area.x) / self.area.l.max(1.0)).clamp(0.0, 1.0) as f64;
        let nova = (self.duracao as f64 * if aproximar { 0.8 } else { 1.25 }) as i64;
        self.mover_para(self.inicio + (f * (self.duracao - nova) as f64) as i64, nova, relogio);
    }

    pub fn pendente(&self) -> bool {
        self.moveu.is_some()
    }

    /// Parou de mexer há 120 ms: consulta o banco de novo (uma vez).
    pub fn parou(&mut self, relogio: f64) -> bool {
        if self.moveu.is_some_and(|m| relogio - m >= 0.12) {
            self.moveu = None;
            return true;
        }
        false
    }

    /// Desenha em `r`; devolve `true` enquanto a linha ainda está aparecendo.
    pub fn desenhar(&mut self, p: &mut Tela, t: &Tema, r: Ret, relogio: f64, agora: i64) -> bool {
        let a = ret(r.x + 52.0, r.y + 8.0, (r.l - 62.0).max(10.0), (r.a - 30.0).max(10.0));
        self.area = a;
        if self.pontos.is_empty() {
            let (x, y) = r.meio();
            p.escrever_no_meio("Ainda sem histórico neste período", x, y + 4.0, 12.0, Peso::Normal, t.fraco);
            return false;
        }
        let (menor, maior) = if self.carga {
            (0.0, 100.0)
        } else {
            let mut base: Vec<&Ponto> = self.visiveis().collect();
            if base.is_empty() {
                base = self.pontos.iter().collect();
            }
            (base.iter().map(|x| x.min).min().unwrap_or(0) as f64 / 1000.0 - 0.05,
             base.iter().map(|x| x.max).max().unwrap_or(0) as f64 / 1000.0 + 0.05)
        };
        let faixa = (maior - menor).max(0.01);
        let (inicio, duracao) = (self.inicio, self.duracao.max(1));
        let px = |q: f64| a.x + a.l * ((q - inicio as f64) / duracao as f64) as f32;
        let py = |v: f64| a.base() - a.a * ((v - menor) / faixa) as f32;

        for &(ini, fim) in &self.faixas {
            let x0 = px(ini as f64).max(a.x);
            let x1 = px(fim as f64).max(px(ini as f64) + 2.0).min(a.direita());
            if x1 > x0 {
                p.retangulo(t.amarelo.alfa(34), x0, a.y, x1, a.base());
            }
        }

        let passo = if self.carga { 25.0 } else { eixo::passo_valor(faixa, ((a.a / 38.0).floor() as f64).max(2.0)) };
        let mut v = (menor / passo).ceil() * passo;
        while v <= maior + 1e-9 {
            let y = py(v);
            p.linha(t.tinta.alfa(20), 1.0, a.x, y, a.direita(), y);
            let s = self.texto(v);
            p.escrever(&s, a.x - 6.0 - largura_texto(&s, 12.0, Peso::Normal), y + 4.0, 12.0, Peso::Normal, t.fraco);
            v += passo;
        }
        let marca_passo = eixo::passo_tempo(self.duracao, ((a.l / 90.0) as i64).max(2));
        let mut marca = eixo::primeira_marca(self.inicio, marca_passo, fuso());
        let formato = if marca_passo >= eixo::DIA { "%d/%m" } else { "%H:%M" };
        while marca <= self.inicio + self.duracao && marca_passo > 0 {
            let s = hora(marca, formato);
            let l = largura_texto(&s, 12.0, Peso::Normal);
            let x = (px(marca as f64) - l / 2.0).max(a.x).min(a.direita() - l);
            p.escrever(&s, x, a.base() + 17.0, 12.0, Peso::Normal, t.fraco);
            marca += marca_passo;
        }

        let revelado = suavizar((relogio - self.revelado) / 0.45) as f32;
        // separa em trechos onde faltam dados
        let mut trechos: Vec<Vec<(f32, f32)>> = vec![Vec::new()];
        let mut anterior: Option<i64> = None;
        for ponto in &self.pontos {
            let q = eixo::momento(ponto.t, self.grupo, self.primeiro, agora);
            if anterior.is_some_and(|x| ponto.t - x > eixo::lacuna(self.grupo)) {
                trechos.push(Vec::new());
            }
            anterior = Some(ponto.t);
            trechos.last_mut().expect("trecho").push((px(q as f64), py(self.valor(ponto.med))));
        }
        let limite = tiny_skia::Rect::from_xywh(a.x - 2.0, a.y - 4.0, ((a.l + 4.0) * revelado).max(0.1), a.a + 8.0)
            .map(tiny_skia::PathBuilder::from_rect);
        p.guardado(|p| {
            if let Some(c) = &limite {
                p.recortar(c);
            }
            for trecho in trechos.iter_mut().filter(|t| !t.is_empty()) {
                if trecho.len() == 1 {
                    trecho.push((trecho[0].0 + 1.0, trecho[0].1));
                }
                let mut area = trecho.clone();
                area.push((trecho[trecho.len() - 1].0, a.base()));
                area.push((trecho[0].0, a.base()));
                p.degrade(poligono(&area, true), (0.0, a.y), (0.0, a.base()),
                    &[(0.0, t.azul.alfa(80)), (1.0, t.azul.alfa(0))]);
                p.riscar_degrade(poligono(trecho, false), (a.x, 0.0), (a.direita(), 0.0),
                    &[(0.0, t.verde), (1.0, t.azul)], 2.4);
            }
        });
        if let Some(mx) = self.mouse {
            self.marcador(p, t, mx, a, &px, &py);
        }
        relogio - self.revelado < 0.45
    }

    fn marcador(&self, p: &mut Tela, t: &Tema, mx: f32, a: Ret, px: &dyn Fn(f64) -> f32, py: &dyn Fn(f64) -> f32) {
        let meio = self.grupo / 2;
        let Some(ponto) = self.pontos.iter()
            .min_by(|x, y| (px((x.t + meio) as f64) - mx).abs().total_cmp(&(px((y.t + meio) as f64) - mx).abs()))
        else { return };
        let x = px((ponto.t + meio) as f64).clamp(a.x, a.direita());
        let y = py(self.valor(ponto.med));
        let mut yy = a.y;
        while yy < a.base() {
            p.linha(t.tinta.alfa(70), 1.0, x, yy, x, (yy + 4.0).min(a.base()));
            yy += 7.0;
        }
        p.circulo(t.branco, x, y, 4.0);
        let volts = ponto.med as f64 / 1000.0;
        let s = format!("{}  •  {} V  •  {}%", hora(ponto.t, "%d/%m %H:%M"), br(format!("{volts:.2}")), porcentagem(volts));
        let l = largura_texto(&s, 12.0, Peso::Normal) + 20.0;
        let r = ret((x - l / 2.0).max(a.x).min(a.direita() - l), a.y, l, 24.0);
        p.encher(poligono(&r.pontos(8.0), true), t.fundo);
        p.riscar(poligono(&r.pontos(8.0), true), t.borda, 1.0);
        p.escrever_no_meio(&s, r.meio().0, r.y + 16.0, 12.0, Peso::Normal, t.branco);
    }
}
