//! Desenha os onze mascotes (parados no tempo e no meio do efeito) e mede o custo.
use energyflow::desenho::mascote::{Humor, Mascote, MODELOS};
use energyflow::desenho::tela::{Peso, Tela};
use energyflow::desenho::tema::tema;

fn main() {
    let saida = std::env::args().nth(1).expect("pasta de saída");
    let fundo = tema(false).fundo;
    let mut ms: Vec<Mascote> = (0..11).map(|i| {
        let mut m = Mascote::novo(i, false);
        m.solto = true;
        m.definir(72, true, Humor::Feliz, 20, 0);
        m.nivel = 72.0;
        m
    }).collect();
    let mut gasto = std::time::Duration::ZERO;
    for k in 0..=57 {
        let mut img = tiny_skia::Pixmap::new(1040, 860).unwrap();
        img.fill(tiny_skia::Color::from_rgba8(fundo.r, fundo.g, fundo.b, 255));
        for (i, m) in ms.iter_mut().enumerate() {
            if k == 15 {
                m.cutucar();
            }
            let mut p = Tela::nova(&mut img);
            p.mover((i % 4) as f32 * 260.0, (i / 4) as f32 * 280.0 + 10.0);
            let inicio = std::time::Instant::now();
            m.pintar(&mut p, 260.0, 260.0, k as f64 / 30.0);
            gasto += inicio.elapsed();
            p.escrever_no_meio(MODELOS[i], 130.0, 268.0, 18.0, Peso::Medio, tema(false).branco);
        }
        if k == 14 || k == 57 {
            img.save_png(format!("{saida}/rust-{k}.png")).unwrap();
        }
    }
    println!("{:.2} ms por mascote", gasto.as_secs_f64() * 1000.0 / (58.0 * 11.0));
}
