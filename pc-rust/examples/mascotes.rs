//! Desenha os onze mascotes em vários estados, para comparar com o desenho antigo, e mede o custo.
use energyflow::desenho::mascote::{Humor, Mascote, MODELOS};
use energyflow::desenho::tela::{Peso, Tela};
use energyflow::desenho::tema::tema;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

fn main() {
    let saida = std::env::args().nth(1).expect("pasta de saída");
    // nome, porcentagem, humor, fluxo, tema claro, solto, quadro
    let casos = [("carregando", 45, Humor::Carregando, 1, false, false), ("bateria", 60, Humor::Atento, -1, false, true),
        ("baixa", 12, Humor::Preocupado, -1, true, true), ("dormindo", 0, Humor::Dormindo, 0, true, false),
        ("cheia", 100, Humor::Feliz, 0, false, false)];
    for (nome, pct, humor, fluxo, claro, solto) in casos {
        let t = tema(claro);
        let mut folha = Pixmap::new(1040, 840).unwrap();
        folha.fill(tiny_skia::Color::from_rgba8(t.fundo.r, t.fundo.g, t.fundo.b, 255));
        for i in 0..11 {
            let mut m = Mascote::novo(i, false);
            m.solto = solto;
            m.usar_tema(t);
            m.definir(pct, nome != "dormindo", humor, 20, fluxo);
            m.nivel = pct as f32;
            let mut img = Pixmap::new(260, 260).unwrap();
            for k in 0..=40 {
                img.fill(tiny_skia::Color::TRANSPARENT);
                m.pintar(&mut Tela::nova(&mut img), 260.0, 260.0, k as f64 / 30.0);
            }
            let (x, y) = ((i % 4) as i32 * 260, (i / 4) as i32 * 280);
            folha.draw_pixmap(x, y, img.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            Tela::nova(&mut folha).escrever_no_meio(MODELOS[i], x as f32 + 130.0, y as f32 + 268.0, 16.0, Peso::Medio, t.branco);
        }
        folha.save_png(format!("{saida}/rust-{nome}.png")).unwrap();
    }
    // o custo de um quadro do mascote solto, na janela do tamanho dele
    for escala in [1.0f32, 1.5] {
        let lado = (175.0 * escala).round() as u32;
        let mut img = Pixmap::new(lado, lado).unwrap();
        let mut gasto = std::time::Duration::ZERO;
        for i in 0..11 {
            let mut m = Mascote::novo(i, false);
            m.solto = true;
            m.definir(72, true, Humor::Feliz, 20, 0);
            for k in 0..200 {
                let inicio = std::time::Instant::now();
                img.fill(tiny_skia::Color::TRANSPARENT);
                let mut p = Tela::nova(&mut img);
                p.escalar(escala, escala);
                m.pintar(&mut p, 174.0, 174.0, k as f64 / 60.0);
                gasto += inicio.elapsed();
            }
        }
        println!("solto a {escala}x: {:.2} ms por quadro", gasto.as_secs_f64() * 1000.0 / 2200.0);
    }
}
