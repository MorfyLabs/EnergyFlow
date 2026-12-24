//! Um "pincel" sobre o tiny-skia: transformações, formas, degradês, recorte e texto.

use std::sync::OnceLock;

use ab_glyph::{Font, FontRef, OutlineCurve};
use tiny_skia::{FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path,
    PathBuilder, Pixmap, Point, RadialGradient, Shader, SpreadMode, Stroke, Transform};

use super::tema::Cor;

#[derive(Clone, Copy, PartialEq)]
pub enum Peso {
    Normal,
    Medio,
    Forte,
    Negrito, // o Forte engrossado: a fonte não tem o peso 700
}

fn fonte(peso: Peso) -> &'static FontRef<'static> {
    static F: OnceLock<[FontRef<'static>; 3]> = OnceLock::new();
    let f = F.get_or_init(|| {
        [include_bytes!("../../../app/assets/fontes/outfit_normal.ttf").as_slice(),
         include_bytes!("../../../app/assets/fontes/outfit_medio.ttf").as_slice(),
         include_bytes!("../../../app/assets/fontes/outfit_forte.ttf").as_slice()]
        .map(|b| FontRef::try_from_slice(b).expect("fonte embutida"))
    });
    &f[(peso as usize).min(2)]
}

fn escala(f: &FontRef, px: f32) -> f32 {
    px / f.units_per_em().unwrap_or(1000.0)
}

pub fn largura_texto(texto: &str, px: f32, peso: Peso) -> f32 {
    let f = fonte(peso);
    let mut l = 0.0;
    let mut antes = None;
    for c in texto.chars() {
        let g = f.glyph_id(c);
        if let Some(a) = antes {
            l += f.kern_unscaled(a, g);
        }
        l += f.h_advance_unscaled(g);
        antes = Some(g);
    }
    l * escala(f, px)
}

/// Quebra o texto em linhas que caibam na largura.
pub fn quebrar(texto: &str, px: f32, peso: Peso, largura: f32) -> Vec<String> {
    let mut linhas = Vec::new();
    for paragrafo in texto.split('\n') {
        let mut linha = String::new();
        for palavra in paragrafo.split_whitespace() {
            let tentativa = if linha.is_empty() { palavra.to_string() } else { format!("{linha} {palavra}") };
            if !linha.is_empty() && largura_texto(&tentativa, px, peso) > largura {
                linhas.push(std::mem::replace(&mut linha, palavra.to_string()));
            } else {
                linha = tentativa;
            }
        }
        linhas.push(linha);
    }
    linhas
}

/// Corta com reticências o que não couber.
pub fn cortar(texto: &str, px: f32, peso: Peso, largura: f32) -> String {
    if largura_texto(texto, px, peso) <= largura {
        return texto.to_string();
    }
    let mut s: String = texto.to_string();
    while !s.is_empty() && largura_texto(&format!("{s}…"), px, peso) > largura {
        s.pop();
    }
    s + "…"
}

/// O texto como um caminho, com a linha de base em (x, y).
fn caminho_texto(texto: &str, x: f32, y: f32, px: f32, peso: Peso) -> Option<Path> {
    let f = fonte(peso);
    let k = escala(f, px);
    let mut p = PathBuilder::new();
    let mut pena = 0.0;
    let mut antes = None;
    for c in texto.chars() {
        let g = f.glyph_id(c);
        if let Some(a) = antes {
            pena += f.kern_unscaled(a, g);
        }
        antes = Some(g);
        if let Some(contorno) = f.outline(g) {
            let q = |pt: ab_glyph::Point| (x + (pena + pt.x) * k, y - pt.y * k);
            let mut fim: Option<ab_glyph::Point> = None;
            for curva in contorno.curves {
                let inicio = match curva {
                    OutlineCurve::Line(a, _) | OutlineCurve::Quad(a, _, _) | OutlineCurve::Cubic(a, _, _, _) => a,
                };
                if fim != Some(inicio) {
                    let (mx, my) = q(inicio);
                    p.move_to(mx, my);
                }
                match curva {
                    OutlineCurve::Line(_, b) => {
                        let (bx, by) = q(b);
                        p.line_to(bx, by);
                        fim = Some(b);
                    }
                    OutlineCurve::Quad(_, b, c) => {
                        let ((bx, by), (cx, cy)) = (q(b), q(c));
                        p.quad_to(bx, by, cx, cy);
                        fim = Some(c);
                    }
                    OutlineCurve::Cubic(_, b, c, d) => {
                        let ((bx, by), (cx, cy), (dx, dy)) = (q(b), q(c), q(d));
                        p.cubic_to(bx, by, cx, cy, dx, dy);
                        fim = Some(d);
                    }
                }
            }
        }
        pena += f.h_advance_unscaled(g);
    }
    p.finish()
}

/// Caminho feito de retas e curvas (um atalho para o `PathBuilder`).
#[derive(Default)]
pub struct Caminho(PathBuilder);

impl Caminho {
    pub fn novo(x: f32, y: f32) -> Caminho {
        let mut c = Caminho::default();
        c.0.move_to(x, y);
        c
    }
    pub fn mover(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    pub fn linha(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    pub fn quad(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.0.quad_to(cx, cy, x, y);
    }
    pub fn cubica(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.0.cubic_to(ax, ay, bx, by, x, y);
    }
    pub fn fechar(&mut self) {
        self.0.close();
    }
    pub fn fim(self) -> Option<Path> {
        self.0.finish()
    }
}

/// Um polígono; `fechado` junta o último ponto ao primeiro.
pub fn poligono(pontos: &[(f32, f32)], fechado: bool) -> Option<Path> {
    let mut p = PathBuilder::new();
    for (i, &(x, y)) in pontos.iter().enumerate() {
        if i == 0 { p.move_to(x, y) } else { p.line_to(x, y) }
    }
    if fechado {
        p.close();
    }
    p.finish()
}

/// Pontos de um arco de elipse; graus no sentido do relógio a partir das três horas.
pub fn arco_pontos(x0: f32, y0: f32, x1: f32, y1: f32, inicio: f32, giro: f32) -> Vec<(f32, f32)> {
    let (cx, cy, rx, ry) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0) / 2.0, (y1 - y0) / 2.0);
    let n = ((giro.abs() / 4.0).ceil() as usize).max(2);
    (0..=n).map(|i| {
        let a = (inicio + giro * i as f32 / n as f32).to_radians();
        (cx + rx * a.cos(), cy + ry * a.sin())
    }).collect()
}

pub fn retangulo_redondo(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> Vec<(f32, f32)> {
    let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
    let mut v = arco_pontos(x1 - 2.0 * r, y0, x1, y0 + 2.0 * r, -90.0, 90.0);
    v.extend(arco_pontos(x1 - 2.0 * r, y1 - 2.0 * r, x1, y1, 0.0, 90.0));
    v.extend(arco_pontos(x0, y1 - 2.0 * r, x0 + 2.0 * r, y1, 90.0, 90.0));
    v.extend(arco_pontos(x0, y0, x0 + 2.0 * r, y0 + 2.0 * r, 180.0, 90.0));
    v
}

pub struct Tela<'a> {
    pub pixels: &'a mut Pixmap,
    pub base: Transform,
    pub opacidade: f32,
    recorte: Option<Mask>,
}

impl<'a> Tela<'a> {
    pub fn nova(pixels: &'a mut Pixmap) -> Tela<'a> {
        Tela { pixels, base: Transform::identity(), opacidade: 1.0, recorte: None }
    }

    fn cor(&self, c: Cor) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba8(c.r, c.g, c.b, (c.a as f32 * self.opacidade).round() as u8)
    }

    fn tinta(&self, c: Cor) -> Paint<'static> {
        let mut p = Paint::default();
        p.set_color(self.cor(c));
        p.anti_alias = true;
        p
    }

    pub fn mover(&mut self, dx: f32, dy: f32) {
        self.base = self.base.pre_translate(dx, dy);
    }

    pub fn girar(&mut self, graus: f32) {
        self.base = self.base.pre_concat(Transform::from_rotate(graus));
    }

    pub fn escalar(&mut self, sx: f32, sy: f32) {
        self.base = self.base.pre_scale(sx, sy);
    }

    /// Faz algo e depois volta a transformação, a opacidade e o recorte.
    pub fn guardado(&mut self, f: impl FnOnce(&mut Self)) {
        let (base, opacidade, recorte) = (self.base, self.opacidade, self.recorte.clone());
        f(self);
        (self.base, self.opacidade, self.recorte) = (base, opacidade, recorte);
    }

    /// Daqui em diante, só desenha dentro da forma.
    pub fn recortar(&mut self, caminho: &Path) {
        if let Some(mut m) = Mask::new(self.pixels.width(), self.pixels.height()) {
            m.fill_path(caminho, FillRule::Winding, true, self.base);
            self.recorte = Some(m);
        }
    }

    pub fn encher(&mut self, caminho: Option<Path>, c: Cor) {
        if let Some(p) = caminho {
            let t = self.tinta(c);
            self.pixels.fill_path(&p, &t, FillRule::Winding, self.base, self.recorte.as_ref());
        }
    }

    pub fn riscar(&mut self, caminho: Option<Path>, c: Cor, largura: f32) {
        if let Some(p) = caminho {
            let t = self.tinta(c);
            let s = Stroke { width: largura.max(0.01), line_cap: LineCap::Round, line_join: LineJoin::Round,
                ..Stroke::default() };
            self.pixels.stroke_path(&p, &t, &s, self.base, self.recorte.as_ref());
        }
    }

    fn com_shader(&mut self, caminho: Option<Path>, shader: Option<Shader<'static>>) {
        if let (Some(p), Some(s)) = (caminho, shader) {
            let t = Paint { shader: s, anti_alias: true, ..Paint::default() };
            self.pixels.fill_path(&p, &t, FillRule::Winding, self.base, self.recorte.as_ref());
        }
    }

    fn paradas(&self, paradas: &[(f32, Cor)]) -> Vec<GradientStop> {
        paradas.iter().map(|&(p, c)| GradientStop::new(p, self.cor(c))).collect()
    }

    /// Risco pintado com um degradê.
    pub fn riscar_degrade(&mut self, caminho: Option<Path>, de: (f32, f32), ate: (f32, f32), paradas: &[(f32, Cor)],
        largura: f32) {
        let s = LinearGradient::new(Point::from_xy(de.0, de.1), Point::from_xy(ate.0, ate.1),
            self.paradas(paradas), SpreadMode::Pad, Transform::identity());
        if let (Some(p), Some(s)) = (caminho, s) {
            let t = Paint { shader: s, anti_alias: true, ..Paint::default() };
            let risco = Stroke { width: largura, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
            self.pixels.stroke_path(&p, &t, &risco, self.base, self.recorte.as_ref());
        }
    }

    /// Cola uma imagem pronta na posição dada em pixels.
    pub fn colar(&mut self, imagem: &Pixmap, x: i32, y: i32) {
        self.pixels.draw_pixmap(x, y, imagem.as_ref(), &Default::default(), Transform::identity(), self.recorte.as_ref());
    }

    pub fn degrade(&mut self, caminho: Option<Path>, de: (f32, f32), ate: (f32, f32), paradas: &[(f32, Cor)]) {
        let s = LinearGradient::new(Point::from_xy(de.0, de.1), Point::from_xy(ate.0, ate.1),
            self.paradas(paradas), SpreadMode::Pad, Transform::identity());
        self.com_shader(caminho, s);
    }

    pub fn brilho(&mut self, caminho: Option<Path>, x: f32, y: f32, raio: f32, paradas: &[(f32, Cor)]) {
        let c = Point::from_xy(x, y);
        let s = RadialGradient::new(c, c, raio.max(0.1), self.paradas(paradas), SpreadMode::Pad,
            Transform::identity());
        self.com_shader(caminho, s);
    }

    // ------------------------------------------------------------ atalhos

    pub fn linha(&mut self, c: Cor, largura: f32, x0: f32, y0: f32, x1: f32, y1: f32) {
        let mut p = Caminho::novo(x0, y0);
        p.linha(x1, y1);
        // um risco de comprimento zero não apareceria: vira uma bolinha
        if (x1 - x0).abs() + (y1 - y0).abs() < 0.01 {
            self.circulo(c, x0, y0, largura / 2.0);
        } else {
            self.riscar(p.fim(), c, largura);
        }
    }

    pub fn arco(&mut self, c: Cor, largura: f32, r: (f32, f32, f32, f32), inicio: f32, giro: f32) {
        self.riscar(poligono(&arco_pontos(r.0, r.1, r.2, r.3, inicio, giro), false), c, largura);
    }

    pub fn oval(&mut self, c: Cor, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.encher(tiny_skia::Rect::from_ltrb(x0, y0, x1, y1).and_then(PathBuilder::from_oval), c);
    }

    pub fn circulo(&mut self, c: Cor, x: f32, y: f32, r: f32) {
        self.encher(PathBuilder::from_circle(x, y, r), c);
    }

    pub fn retangulo(&mut self, c: Cor, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.encher(tiny_skia::Rect::from_ltrb(x0, y0, x1, y1).map(PathBuilder::from_rect), c);
    }

    pub fn redondo(&mut self, c: Cor, x0: f32, y0: f32, x1: f32, y1: f32, raio: f32) {
        self.encher(poligono(&retangulo_redondo(x0, y0, x1, y1, raio), true), c);
    }

    /// Texto com a linha de base em (x, y).
    pub fn escrever(&mut self, texto: &str, x: f32, y: f32, px: f32, peso: Peso, c: Cor) {
        let caminho = caminho_texto(texto, x, y, px, peso);
        if peso == Peso::Negrito {
            self.riscar(caminho.clone(), c, px * 0.026);
        }
        self.encher(caminho, c);
    }

    pub fn escrever_no_meio(&mut self, texto: &str, x: f32, y: f32, px: f32, peso: Peso, c: Cor) {
        self.escrever(texto, x - largura_texto(texto, px, peso) / 2.0, y, px, peso, c);
    }
}
