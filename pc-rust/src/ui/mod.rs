//! As telas, sem nada do Windows: desenham numa `Tela` e devolvem onde dá para clicar.

pub mod aviso;
pub mod grafico;
pub mod logo;
mod paginas;
pub use paginas::nome_do_evento;

use std::collections::HashMap;

use chrono::{Local, Offset, TimeZone};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

use crate::desenho::mascote::{Humor, Mascote};
use crate::desenho::tela::{largura_texto, poligono, retangulo_redondo, Peso, Tela};
use crate::desenho::tema::{argb, Cor, Tema, BRANCA};
use crate::nucleo::detector::{CARREGANDO, DESCARREGANDO};
use crate::nucleo::estado::Estado;

pub const ABAS: [&str; 4] = ["Início", "Gráficos", "Eventos", "Ajustes"];
pub const MENOR: i32 = 28; // raio do mascote solto, em pixels lógicos
pub const MAIOR: i32 = 130;

/// Diferença do horário local para o UTC, em segundos.
pub fn fuso() -> i64 {
    Local::now().offset().fix().local_minus_utc() as i64
}

pub fn hora(t: i64, formato: &str) -> String {
    Local.timestamp_opt(t, 0).earliest().map(|d| d.format(formato).to_string()).unwrap_or_default()
}

pub fn humor_de(e: &Estado) -> Humor {
    if !e.conectado {
        Humor::Dormindo
    } else if e.modo == CARREGANDO && !e.cheia {
        Humor::Carregando
    } else if e.porcento <= e.prefs.limite && !e.cheia {
        Humor::Preocupado
    } else if e.modo == DESCARREGANDO {
        Humor::Atento
    } else {
        Humor::Feliz
    }
}

/// Começa rápido e freia no fim.
pub fn suavizar(f: f64) -> f64 {
    let r = 1.0 - f.clamp(0.0, 1.0);
    1.0 - r * r * r
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ret {
    pub x: f32,
    pub y: f32,
    pub l: f32,
    pub a: f32,
}

pub fn ret(x: f32, y: f32, l: f32, a: f32) -> Ret {
    Ret { x, y, l, a }
}

impl Ret {
    pub fn contem(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.l && y >= self.y && y < self.y + self.a
    }
    pub fn direita(&self) -> f32 {
        self.x + self.l
    }
    pub fn base(&self) -> f32 {
        self.y + self.a
    }
    pub fn meio(&self) -> (f32, f32) {
        (self.x + self.l / 2.0, self.y + self.a / 2.0)
    }
    pub fn encolher(&self, h: f32, v: f32) -> Ret {
        ret(self.x + h, self.y + v, (self.l - 2.0 * h).max(0.0), (self.a - 2.0 * v).max(0.0))
    }
    pub fn pontos(&self, raio: f32) -> Vec<(f32, f32)> {
        retangulo_redondo(self.x, self.y, self.x + self.l, self.y + self.a, raio)
    }
}

/// O que o programa precisa fazer depois de um clique ou tecla.
#[derive(Clone, Debug, PartialEq)]
pub enum Acao {
    /// Um ajuste de liga/desliga, pela chave do `config.json`.
    Chave(&'static str, bool),
    Tema(u8),
    Modelo(usize),
    Raio(i32),
    Ip(String),
    Numero(&'static str, i64),
    IniciarComWindows(bool),
    Procurar,
    Testar,
    Pdf,
    Csv,
    ApagarEventos,
    ApagarHistorico,
    Demo,
    Atualizar,
    Versoes,
}

/// O que há embaixo do mouse.
#[derive(Clone, Debug, PartialEq)]
pub enum Alvo {
    Menu(usize),
    Botao(Acao),
    Chave(&'static str, bool),
    Barra,
    Campo(&'static str),
    Periodo(usize),
    Tipo(usize),
    Grafico(usize),
    Mascote,
    Conectar,
    Rolagem,
}

/// O que as telas mostram e não vem do `Estado`.
pub struct Info<'a> {
    pub estado: &'a Estado,
    pub tema: Tema,
    pub agora: i64,
    pub inicia_com_windows: bool,
    pub atualizacao: &'a str,
    pub botao_atualizar: &'a str,
    pub busca: &'a str,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tecla {
    Letra(char),
    Apagar,
    Excluir,
    Esquerda,
    Direita,
    Inicio,
    Fim,
    Enter,
    Esc,
    Tudo,
    Colar(String),
    Tab,
}

struct Campo {
    id: &'static str,
    texto: Vec<char>,
    cursor: usize,
    tudo: bool,
}

enum Arrasto {
    Barra,
    Grafico(usize, f32, i64),
    Rolagem(f32, f32),
}

/// A janela principal. `carregar` lê o banco; `desenhar` pinta tudo menos o mascote
/// animado; `vivo` pinta só ele, por cima, sem refazer o resto.
pub struct Janela {
    pub aba: usize,
    pub mouse: (f32, f32),
    alvos: Vec<(Ret, Alvo)>,
    campo: Option<Campo>,
    arrasto: Option<Arrasto>,
    pub(crate) graficos: [grafico::Grafico; 3],
    pub(crate) mascote: Mascote,
    pub(crate) area_mascote: Option<Ret>,
    pub(crate) dados: paginas::Dados,
    rolado: [f32; 2], // Ajustes e Eventos: onde está e aonde vai
    destino: [f32; 2],
    pub(crate) alcance: [f32; 2],
    fundo: Option<(Pixmap, bool)>,
    minis: HashMap<(usize, bool, u32), Pixmap>,
    chaves: HashMap<&'static str, f32>, // posição (0 a 1) de cada chave animada
    animando: bool,
    surgir: Option<f64>,
    relogio: f64,
    carregado: Option<(u64, usize, f64, bool)>,
}

impl Default for Janela {
    fn default() -> Janela {
        Janela::nova()
    }
}

impl Janela {
    pub fn nova() -> Janela {
        use grafico::Grafico;
        use crate::nucleo::eixo::{DIA, HORA};
        Janela { aba: 0, mouse: (-1.0, -1.0), alvos: Vec::new(), campo: None, arrasto: None,
            graficos: [Grafico::novo(HORA, false), Grafico::novo(DIA, false), Grafico::novo(DIA, true)],
            mascote: Mascote::novo(0, false), area_mascote: None, dados: Default::default(),
            rolado: [0.0; 2], destino: [0.0; 2], alcance: [0.0; 2], fundo: None, minis: HashMap::new(),
            chaves: HashMap::new(), animando: false, surgir: None, relogio: 0.0, carregado: None }
    }

    /// Há algo se mexendo além do mascote? (o resto da tela precisa ser redesenhado)
    pub fn animando(&self) -> bool {
        self.animando
    }

    pub fn tem_mascote(&self) -> bool {
        self.area_mascote.is_some()
    }

    pub fn arrastando(&self) -> bool {
        self.arrasto.is_some()
    }

    pub fn editando(&self) -> bool {
        self.campo.is_some()
    }

    /// Janela fechada: devolve a memória dos desenhos guardados.
    pub fn liberar(&mut self) {
        self.fundo = None;
        self.minis.clear();
        self.carregado = None;
    }

    /// Ao abrir a janela ou mudar o histórico: lê de novo.
    pub fn esquecer(&mut self) {
        self.carregado = None;
    }

    pub fn carregar(&mut self, e: &Estado, agora: i64, relogio: f64) {
        let pagina = self.pagina(e);
        let vale = match self.carregado {
            Some((v, p, quando, demo)) => v == e.versao && p == pagina && demo == e.demo
                && relogio - quando < if pagina == 0 { 10.0 } else { 30.0 },
            None => false,
        };
        if vale {
            return;
        }
        self.carregado = Some((e.versao, pagina, relogio, e.demo));
        self.dados.carregar(pagina, e, agora, &mut self.graficos);
    }

    /// 0 a 3 são as abas; 4 é a tela de procurar.
    pub(crate) fn pagina(&self, e: &Estado) -> usize {
        if self.aba == 0 && !e.demo && !e.conectado && e.banco.quantidade().unwrap_or(0) == 0 {
            4
        } else {
            self.aba
        }
    }

    pub fn ir(&mut self, aba: usize, relogio: f64) {
        if aba != self.aba {
            self.surgir = Some(relogio);
            if aba == 1 || aba == 0 {
                let quais: &[usize] = if aba == 1 { &[2] } else { &[0, 1] };
                for &i in quais {
                    self.graficos[i].revelar(relogio);
                }
            }
        }
        self.aba = aba;
        self.campo = None;
        self.carregado = None;
    }

    pub(crate) fn alvo(&mut self, r: Ret, a: Alvo) {
        self.alvos.push((r, a));
    }

    pub fn sob(&self, x: f32, y: f32) -> Option<&Alvo> {
        self.alvos.iter().rev().find(|(r, _)| r.contem(x, y)).map(|(_, a)| a)
    }

    pub(crate) fn em_cima(&self, r: Ret) -> bool {
        r.contem(self.mouse.0, self.mouse.1)
    }

    pub(crate) fn rolagem(&self, i: usize) -> f32 {
        self.rolado[i]
    }

    fn qual_rolagem(&self) -> Option<usize> {
        match self.aba {
            3 => Some(0),
            2 => Some(1),
            _ => None,
        }
    }

    pub(crate) fn limitar_rolagem(&mut self, i: usize, alcance: f32) {
        self.alcance[i] = alcance.max(0.0);
        self.rolado[i] = self.rolado[i].clamp(0.0, self.alcance[i]);
        self.destino[i] = self.destino[i].clamp(0.0, self.alcance[i]);
    }

    // ------------------------------------------------------------ peças

    pub(crate) fn cartao(&self, p: &mut Tela, t: &Tema, r: Ret) {
        let pontos = r.pontos(22.0);
        p.encher(poligono(&pontos, true), t.cartao);
        p.riscar(poligono(&pontos, true), t.borda, 1.0);
    }

    /// Largura natural de um botão com esse texto.
    pub(crate) fn largura_botao(texto: &str) -> f32 {
        largura_texto(texto, 14.0, Peso::Medio) + 34.0
    }

    pub(crate) fn botao(&mut self, p: &mut Tela, t: &Tema, r: Ret, texto: &str, marcado: bool, a: Alvo) {
        let pontos = r.pontos(14.0);
        let fundo = if marcado { t.azul.alfa(70) } else if self.em_cima(r) { t.tinta.alfa(34) } else { t.tinta.alfa(16) };
        p.encher(poligono(&pontos, true), fundo);
        p.riscar(poligono(&pontos, true), if marcado { t.azul } else { t.borda }, 1.0);
        let (x, y) = r.meio();
        p.escrever_no_meio(texto, x, y + 5.0, 14.0, if marcado { Peso::Forte } else { Peso::Normal }, t.branco);
        self.alvo(r, a);
    }

    pub(crate) fn chave(&mut self, p: &mut Tela, t: &Tema, x: f32, y: f32, id: &'static str, ligada: bool) {
        let alvo = if ligada { 1.0 } else { 0.0 };
        let pos = self.chaves.entry(id).or_insert(alvo);
        if (*pos - alvo).abs() > 0.02 {
            *pos += (alvo - *pos) * 0.3;
            self.animando = true;
        } else {
            *pos = alvo;
        }
        let f = *pos;
        let fora = t.tinta.alfa(50);
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * f).round() as u8;
        let cor = Cor { r: m(fora.r, t.verde.r), g: m(fora.g, t.verde.g), b: m(fora.b, t.verde.b), a: m(fora.a, 255) };
        p.redondo(cor, x, y, x + 46.0, y + 26.0, 13.0);
        p.circulo(BRANCA, x + 13.0 + 20.0 * f, y + 13.0, 10.0);
        self.alvo(ret(x, y, 46.0, 26.0), Alvo::Chave(id, ligada));
    }

    pub(crate) fn barra(&mut self, p: &mut Tela, t: &Tema, r: Ret, valor: i32) {
        let f = (valor - MENOR) as f32 / (MAIOR - MENOR) as f32;
        let x = r.x + 9.0 + (r.l - 18.0) * f.clamp(0.0, 1.0);
        let y = r.y + r.a / 2.0;
        p.redondo(t.tinta.alfa(40), r.x, y - 3.0, r.direita(), y + 3.0, 3.0);
        p.redondo(t.verde, r.x, y - 3.0, x, y + 3.0, 3.0);
        p.circulo(BRANCA, x, y, 9.0);
        self.alvo(r, Alvo::Barra);
    }

    /// Caixa de texto de uma linha. `valor` é o que aparece quando não está sendo editada.
    pub(crate) fn campo_texto(&mut self, p: &mut Tela, t: &Tema, r: Ret, id: &'static str, valor: &str, dica: &str) {
        let editando = self.campo.as_ref().filter(|c| c.id == id);
        let pontos = r.pontos(12.0);
        p.encher(poligono(&pontos, true), t.tinta.alfa(12));
        p.riscar(poligono(&pontos, true), if editando.is_some() { t.azul } else { t.borda }, 1.0);
        let (x, y) = (r.x + 13.0, r.y + r.a / 2.0 + 5.0);
        let texto: String = editando.map_or_else(|| valor.to_string(), |c| c.texto.iter().collect());
        if let Some(c) = editando {
            let antes: String = c.texto[..c.cursor].iter().collect();
            if c.tudo {
                let l = largura_texto(&texto, 14.0, Peso::Normal);
                p.retangulo(t.azul.alfa(90), x, r.y + 8.0, x + l, r.base() - 8.0);
            }
            let cx = x + largura_texto(&antes, 14.0, Peso::Normal);
            p.linha(t.branco, 1.2, cx + 0.5, r.y + 9.0, cx + 0.5, r.base() - 9.0);
        }
        if texto.is_empty() {
            p.escrever(dica, x, y, 14.0, Peso::Normal, t.fraco);
        } else {
            p.escrever(&texto, x, y, 14.0, Peso::Normal, t.branco);
        }
        self.alvo(r, Alvo::Campo(id));
    }

    // ------------------------------------------------------------ quadro

    fn fundo_de(&mut self, largura: u32, altura: u32, t: &Tema) -> &Pixmap {
        let serve = matches!(&self.fundo, Some((p, c)) if p.width() == largura && p.height() == altura && *c == t.claro);
        if !serve {
            let mut pix = Pixmap::new(largura.max(1), altura.max(1)).expect("fundo");
            aurora(&mut Tela::nova(&mut pix), largura as f32, altura as f32, t);
            self.fundo = Some((pix, t.claro));
        }
        &self.fundo.as_ref().expect("fundo").0
    }

    /// Pinta a janela inteira, menos o mascote animado. `escala` é a do monitor.
    pub fn desenhar(&mut self, pix: &mut Pixmap, escala: f32, info: &Info, relogio: f64) {
        self.relogio = relogio;
        self.animando = false;
        let (lf, af) = (pix.width(), pix.height());
        let t = info.tema;
        // o fundo é desenhado em pixels de verdade, uma vez, e copiado
        let fundo = self.fundo_de(lf, af, &t);
        pix.data_mut().copy_from_slice(fundo.data());
        for i in 0..2 {
            if (self.destino[i] - self.rolado[i]).abs() > 0.5 {
                self.rolado[i] += (self.destino[i] - self.rolado[i]) * 0.3;
                self.animando = true;
            } else {
                self.rolado[i] = self.destino[i];
            }
        }
        self.alvos.clear();
        self.area_mascote = None;
        let (l, a) = (lf as f32 / escala, af as f32 / escala);
        let mut p = Tela::nova(pix);
        p.escalar(escala, escala);
        self.lateral(&mut p, info, a);
        let pagina = self.pagina(info.estado);
        let area = ret(262.0, 58.0, l - 278.0, a - 74.0);
        if pagina == 4 {
            self.procurando(&mut p, info, ret(262.0, 16.0, l - 278.0, a - 32.0));
        } else {
            p.escrever(ABAS[pagina], 262.0, 44.0, 28.0, Peso::Forte, t.branco);
            match pagina {
                0 => self.inicio(&mut p, info, area),
                1 => self.graficos_(&mut p, info, area),
                2 => self.eventos(&mut p, info, area),
                _ => self.ajustes(&mut p, info, area),
            }
        }
        // a tela nova aparece sobre o fundo: um véu com o próprio fundo vai sumindo
        if let Some(desde) = self.surgir {
            let f = (relogio - desde) / 0.22;
            if f >= 1.0 {
                self.surgir = None;
            } else {
                self.animando = true;
                let r = tiny_skia::IntRect::from_xywh((262.0 * escala) as i32, 0,
                    lf.saturating_sub((262.0 * escala) as u32).max(1), af);
                if let Some(veu) = r.and_then(|r| self.fundo.as_ref()?.0.as_ref().clone_rect(r)) {
                    let tinta = PixmapPaint { opacity: 1.0 - suavizar(f) as f32, ..Default::default() };
                    pix.draw_pixmap((262.0 * escala) as i32, 0, veu.as_ref(), &tinta, Transform::identity(), None);
                }
            }
        }
    }

    /// O mascote da tela, desenhado por cima. Devolve o retângulo (em pixels) que mudou.
    pub fn vivo(&mut self, pix: &mut Pixmap, escala: f32, info: &Info, relogio: f64) -> Option<Ret> {
        let r = self.area_mascote?;
        let e = info.estado;
        self.mascote.estilo = e.prefs.modelo.min(10);
        self.mascote.usar_tema(info.tema);
        if self.pagina(e) == 4 {
            self.mascote.definir(0, false, Humor::Dormindo, 20, 0);
        } else {
            self.mascote.definir(e.porcento, e.conectado, humor_de(e), e.prefs.limite, e.fluxo());
        }
        // desenha num recorte próprio: nada sai do lugar do mascote
        let (larg, alt) = (pix.width() as usize, pix.height() as usize);
        let x0 = ((r.x * escala).floor().max(0.0) as usize).min(larg);
        let y0 = ((r.y * escala).floor().max(0.0) as usize).min(alt);
        let x1 = (((r.x + r.l) * escala).ceil().max(0.0) as usize).min(larg);
        let y1 = (((r.y + r.a) * escala).ceil().max(0.0) as usize).min(alt);
        let (l, a) = ((x1 - x0) as u32, (y1 - y0) as u32);
        let mut palco = Pixmap::new(l, a)?;
        let linha = l as usize * 4;
        for i in 0..a as usize {
            let de = ((y0 + i) * larg + x0) * 4;
            palco.data_mut()[i * linha..(i + 1) * linha].copy_from_slice(&pix.data()[de..de + linha]);
        }
        let mut p = Tela::nova(&mut palco);
        p.escalar(escala, escala);
        p.mover(r.x - x0 as f32 / escala, r.y - y0 as f32 / escala);
        self.mascote.pintar(&mut p, r.l, r.a, relogio);
        for i in 0..a as usize {
            let para = ((y0 + i) * larg + x0) * 4;
            pix.data_mut()[para..para + linha].copy_from_slice(&palco.data()[i * linha..(i + 1) * linha]);
        }
        Some(ret(x0 as f32, y0 as f32, l as f32, a as f32))
    }

    pub(crate) fn mini(&mut self, p: &mut Tela, t: &Tema, modelo: usize, x: f32, y: f32) {
        let escala = p.base.sx;
        let lado = (68.0 * escala).round().max(8.0) as u32;
        let pix = self.minis.entry((modelo, t.claro, lado)).or_insert_with(|| {
            let mut pix = Pixmap::new(lado, lado).expect("miniatura");
            let mut m = Mascote::novo(modelo, true);
            m.usar_tema(*t);
            m.definir(72, true, Humor::Feliz, 20, 0);
            let mut tela = Tela::nova(&mut pix);
            tela.escalar(escala, escala);
            m.pintar(&mut tela, 68.0, 68.0, 0.0);
            pix
        });
        // cola na posição exata em pixels, respeitando o recorte da rolagem
        let (px, py) = (p.base.tx + x * escala, p.base.ty + y * escala);
        p.colar(pix, px.round() as i32, py.round() as i32);
    }

    // ------------------------------------------------------------ entrada

    /// O mouse se moveu. `true` se precisa redesenhar.
    pub fn mover(&mut self, x: f32, y: f32) -> bool {
        let antes = self.sob(self.mouse.0, self.mouse.1).cloned();
        self.mouse = (x, y);
        match self.arrasto {
            Some(Arrasto::Grafico(i, x0, inicio)) => {
                self.graficos[i].arrastar(x - x0, inicio, self.relogio);
                return true;
            }
            Some(Arrasto::Rolagem(y0, r0)) => {
                if let Some(i) = self.qual_rolagem() {
                    let v = (r0 + (y - y0) * self.alcance[i] / 200.0).clamp(0.0, self.alcance[i]);
                    (self.rolado[i], self.destino[i]) = (v, v);
                }
                return true;
            }
            _ => {}
        }
        let mut mudou = antes.as_ref() != self.sob(x, y);
        for g in &mut self.graficos {
            mudou |= g.passar(x, y);
        }
        mudou
    }

    pub fn saiu(&mut self) {
        self.mover(-1.0, -1.0);
    }

    /// Botão esquerdo apertado.
    pub fn apertar(&mut self, x: f32, y: f32, relogio: f64) -> Vec<Acao> {
        self.mouse = (x, y);
        let alvo = self.sob(x, y).cloned();
        let mut acoes = Vec::new();
        if !matches!(&alvo, Some(Alvo::Campo(id)) if self.campo.as_ref().is_some_and(|c| c.id == *id)) {
            acoes.extend(self.confirmar());
        }
        match alvo {
            Some(Alvo::Menu(i)) => self.ir(i, relogio),
            Some(Alvo::Botao(a)) => acoes.push(a),
            Some(Alvo::Chave(k, ligada)) => acoes.push(if k == "iniciar" {
                Acao::IniciarComWindows(!ligada)
            } else if k == "demo" {
                Acao::Demo
            } else {
                Acao::Chave(k, !ligada)
            }),
            Some(Alvo::Barra) => {
                self.arrasto = Some(Arrasto::Barra);
                acoes.extend(self.na_barra(x));
            }
            Some(Alvo::Campo(id)) => {
                if self.campo.as_ref().is_none_or(|c| c.id != id) {
                    self.campo = Some(Campo { id, texto: Vec::new(), cursor: 0, tudo: false });
                }
            }
            Some(Alvo::Periodo(i)) => {
                self.graficos[2].periodo_novo(grafico::PERIODOS[i].1, relogio);
                self.carregado = None;
            }
            Some(Alvo::Tipo(i)) => self.graficos[2].carga = i == 1,
            Some(Alvo::Grafico(i)) if self.graficos[i].navegavel => {
                self.arrasto = Some(Arrasto::Grafico(i, x, self.graficos[i].inicio));
            }
            Some(Alvo::Mascote) => self.mascote.cutucar(),
            Some(Alvo::Rolagem) => {
                if let Some(i) = self.qual_rolagem() {
                    self.arrasto = Some(Arrasto::Rolagem(y, self.rolado[i]));
                }
            }
            Some(Alvo::Conectar) => acoes.extend(self.conectar()),
            _ => {}
        }
        acoes
    }

    pub fn soltar(&mut self) {
        self.arrasto = None;
    }

    pub fn arrastar_barra(&mut self, x: f32) -> Option<Acao> {
        if matches!(self.arrasto, Some(Arrasto::Barra)) { self.na_barra(x) } else { None }
    }

    fn na_barra(&self, x: f32) -> Option<Acao> {
        let r = self.alvos.iter().find(|(_, a)| *a == Alvo::Barra)?.0;
        let f = ((x - r.x - 9.0) / (r.l - 18.0)).clamp(0.0, 1.0);
        Some(Acao::Raio(MENOR + ((MAIOR - MENOR) as f32 * f).round() as i32))
    }

    /// Roda do mouse; `passos` positivo é para cima. `true` se precisa redesenhar.
    pub fn roda(&mut self, passos: f32) -> bool {
        if let Some(Alvo::Grafico(i)) = self.sob(self.mouse.0, self.mouse.1).cloned() {
            if self.graficos[i].navegavel {
                self.graficos[i].zoom(self.mouse.0, passos > 0.0, self.relogio);
                return true;
            }
        }
        if let Some(i) = self.qual_rolagem() {
            self.destino[i] = (self.destino[i] - passos * 120.0).clamp(0.0, self.alcance[i]);
            return true;
        }
        false
    }

    /// O gráfico foi movido e parou: hora de consultar o banco de novo.
    pub fn consultar_depois(&mut self, e: &Estado, agora: i64, relogio: f64) -> bool {
        if self.aba != 1 || !self.graficos[2].parou(relogio) {
            return false;
        }
        self.dados.numeros_do_grafico(e, &mut self.graficos[2], agora);
        true
    }

    pub fn espera_consulta(&self) -> bool {
        self.aba == 1 && self.graficos[2].pendente()
    }

    /// Enter ou clique fora: o que foi digitado vale.
    pub fn confirmar(&mut self) -> Option<Acao> {
        let c = self.campo.take()?;
        if c.texto.is_empty() && c.id != "ip" {
            return None;
        }
        let texto: String = c.texto.iter().collect::<String>().trim().to_string();
        match c.id {
            "ip" => (texto.is_empty() || ip_valido(&texto)).then_some(Acao::Ip(texto)),
            "ip_busca" => {
                self.campo = Some(c);
                None
            }
            id => {
                let (menor, maior) = match id {
                    "mah" => (100, 100_000),
                    "watts" => (1, 500),
                    _ => (5, 90),
                };
                let v: i64 = texto.parse().ok()?;
                (menor..=maior).contains(&v).then_some(Acao::Numero(id, v))
            }
        }
    }

    fn conectar(&mut self) -> Option<Acao> {
        let texto: String = self.campo.as_ref().filter(|c| c.id == "ip_busca")?.texto.iter().collect();
        let texto = texto.trim().to_string();
        if !ip_valido(&texto) {
            return None;
        }
        self.campo = None;
        Some(Acao::Ip(texto))
    }

    /// Começa a edição já com o texto atual (chamado depois de clicar no campo).
    pub fn preencher_campo(&mut self, e: &Estado) {
        let Some(c) = &mut self.campo else { return };
        if !c.texto.is_empty() || c.cursor != 0 || c.id == "ip_busca" {
            return;
        }
        let p = &e.prefs;
        let valor = match c.id {
            "ip" => p.ip.clone(),
            "mah" => p.mah.to_string(),
            "watts" => p.watts.to_string(),
            _ => p.limite.to_string(),
        };
        c.texto = valor.chars().collect();
        c.cursor = c.texto.len();
    }

    /// O texto selecionado, para Ctrl+C.
    pub fn copiar(&self) -> Option<String> {
        self.campo.as_ref().filter(|c| c.tudo).map(|c| c.texto.iter().collect())
    }

    pub fn tecla(&mut self, tecla: Tecla) -> Vec<Acao> {
        let Some(c) = &mut self.campo else { return Vec::new() };
        let limpar = |c: &mut Campo| {
            if std::mem::take(&mut c.tudo) {
                c.texto.clear();
                c.cursor = 0;
                return true;
            }
            false
        };
        let entra = |c: &mut Campo, letra: char| {
            let serve = if c.id.starts_with("ip") { letra.is_ascii_digit() || letra == '.' } else { letra.is_ascii_digit() };
            if serve && c.texto.len() < 15 {
                c.texto.insert(c.cursor, letra);
                c.cursor += 1;
            }
        };
        match tecla {
            Tecla::Letra(l) => {
                limpar(c);
                entra(c, l);
            }
            Tecla::Colar(s) => {
                limpar(c);
                s.chars().for_each(|l| entra(c, l));
            }
            Tecla::Apagar => {
                if !limpar(c) && c.cursor > 0 {
                    c.cursor -= 1;
                    c.texto.remove(c.cursor);
                }
            }
            Tecla::Excluir => {
                if !limpar(c) && c.cursor < c.texto.len() {
                    c.texto.remove(c.cursor);
                }
            }
            Tecla::Esquerda => (c.cursor, c.tudo) = (c.cursor.saturating_sub(1), false),
            Tecla::Direita => (c.cursor, c.tudo) = ((c.cursor + 1).min(c.texto.len()), false),
            Tecla::Inicio => (c.cursor, c.tudo) = (0, false),
            Tecla::Fim => (c.cursor, c.tudo) = (c.texto.len(), false),
            Tecla::Tudo => c.tudo = true,
            Tecla::Esc => self.campo = None,
            Tecla::Enter | Tecla::Tab => {
                return if c.id == "ip_busca" {
                    self.conectar().into_iter().collect()
                } else {
                    self.confirmar().into_iter().collect()
                };
            }
        }
        Vec::new()
    }
}

pub fn ip_valido(texto: &str) -> bool {
    texto.parse::<std::net::Ipv4Addr>().is_ok()
}

/// O fundo: três luzes suaves e algumas estrelinhas.
pub fn aurora(p: &mut Tela, largura: f32, altura: f32, t: &Tema) {
    p.retangulo(t.fundo, 0.0, 0.0, largura, altura);
    let raio = largura.max(altura) * 0.45;
    for (cor, x, y) in [(t.verde, 0.05, 0.08), (t.lilas, 1.0, 0.34), (t.azul, 0.2, 0.92)] {
        let (cx, cy) = (largura * x, altura * y);
        p.brilho(tiny_skia::Rect::from_xywh(0.0, 0.0, largura, altura).map(tiny_skia::PathBuilder::from_rect),
            cx, cy, raio, &[(0.0, cor.alfa(if t.claro { 0x2E } else { 0x3D })), (1.0, cor.alfa(0))]);
    }
    for i in 0..18 {
        let n = i as f32;
        let r = if i % 3 == 0 { 1.6 } else { 1.0 };
        p.circulo(argb(0x00FFFFFF).alfa(35 + i * 3), largura * ((n * 0.618 + 0.11) % 1.0),
            altura * ((n * 0.377 + 0.05) % 1.0), r);
    }
}
