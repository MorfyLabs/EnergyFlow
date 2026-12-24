//! Desenha as telas em PNG com os dados de exemplo, para conferir sem o Windows.
use energyflow::desenho::tema::tema;
use energyflow::nucleo::banco::Banco;
use energyflow::nucleo::demo;
use energyflow::nucleo::estado::{Estado, Prefs};
use energyflow::ui::{aviso, Info, Janela};

fn main() {
    let saida = std::env::args().nth(1).expect("pasta de saída");
    let agora = chrono::Utc::now().timestamp();
    let mut banco = Banco::memoria().unwrap();
    demo::preencher(&mut banco, agora).unwrap();
    let mut e = Estado::novo(banco, Prefs { modelo: 0, ..Prefs::default() }, agora, 0.0);
    e.demo = true;
    e.aplicar_demo(13.0);
    let mut j = Janela::nova();
    let foto = |j: &mut Janela, e: &Estado, claro: bool, nome: &str| {
        let mut pix = tiny_skia::Pixmap::new(1200, 760).unwrap();
        j.esquecer();
        j.carregar(e, agora, 0.0);
        let info = Info { estado: e, tema: tema(claro), agora, inicia_com_windows: false, atualizacao: "",
            botao_atualizar: "Procurar atualização", busca: "" };
        let t0 = std::time::Instant::now();
        j.desenhar(&mut pix, 1.0, &info, 100.0);
        let t1 = std::time::Instant::now();
        j.desenhar(&mut pix, 1.0, &info, 100.0);
        let fixo = t1.elapsed();
        for k in 0..30 {
            let mut copia = pix.clone();
            j.vivo(&mut copia, 1.0, &info, 100.0 + k as f64 / 30.0);
        }
        j.vivo(&mut pix, 1.0, &info, 101.0);
        println!("{nome}: primeira {:?}, redesenho {:?}", t1 - t0, fixo);
        pix.save_png(format!("{saida}/r-{nome}.png")).unwrap();
    };
    for (i, nome) in ["inicio", "graficos", "eventos", "ajustes"].into_iter().enumerate() {
        j.ir(i, 0.0);
        foto(&mut j, &e, false, nome);
    }
    j.mouse = (600.0, 400.0);
    j.roda(-6.0);
    for _ in 0..40 {
        foto_silenciosa(&mut j, &e, agora);
    }
    foto(&mut j, &e, false, "ajustes2");
    j.ir(0, 0.0);
    foto(&mut j, &e, true, "inicio-claro");
    let vazio = Estado::novo(Banco::memoria().unwrap(), Prefs::default(), agora, 0.0);
    foto(&mut j, &vazio, false, "procurando");

    let mut pix = tiny_skia::Pixmap::new(380, 108).unwrap();
    let mut m = energyflow::desenho::mascote::Mascote::novo(0, false);
    m.solto = true;
    m.definir(72, true, energyflow::desenho::mascote::Humor::Carregando, 20, 1);
    m.nivel = 72.0;
    aviso::desenhar(&mut energyflow::desenho::tela::Tela::nova(&mut pix), &tema(false), "Possível falta de energia",
        "O roteador parece estar na bateria: 72%", &mut m, 0.7, 1.0);
    pix.save_png(format!("{saida}/r-aviso.png")).unwrap();
}

fn foto_silenciosa(j: &mut Janela, e: &Estado, agora: i64) {
    let mut pix = tiny_skia::Pixmap::new(1200, 760).unwrap();
    let info = Info { estado: e, tema: tema(false), agora, inicia_com_windows: false, atualizacao: "",
        botao_atualizar: "Procurar atualização", busca: "" };
    j.desenhar(&mut pix, 1.0, &info, 100.0);
}
