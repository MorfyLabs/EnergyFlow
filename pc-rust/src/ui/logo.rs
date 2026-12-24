//! O logo do app (a pilha com rostinho), o mesmo desenho do ícone do celular.

use crate::desenho::tela::{Caminho, Tela};
use crate::desenho::tema::argb;

pub fn desenhar(p: &mut Tela, x: f32, y: f32, lado: f32) {
    let (fundo, verde) = (argb(0xFF111736), argb(0xFF35E0A1));
    p.guardado(|p| {
        p.mover(x, y);
        p.escalar(lado / 108.0, lado / 108.0);
        p.redondo(fundo, 0.0, 0.0, 108.0, 108.0, 28.0);
        p.mover(54.0, 54.0);
        p.escalar(1.22, 1.22); // no quadrado, a pilha ocupa mais do que no ícone redondo
        p.mover(-54.0, -54.0);
        p.redondo(verde, 43.0, 24.0, 65.0, 36.0, 3.0);
        p.redondo(verde, 32.0, 30.0, 76.0, 82.0, 11.0);
        for x in [44.0, 64.0] {
            p.circulo(fundo, x, 53.0, 4.0);
        }
        let mut boca = Caminho::novo(47.0, 64.0);
        boca.quad(54.0, 71.0, 61.0, 64.0);
        p.riscar(boca.fim(), fundo, 3.5);
        for x in [39.0, 69.0] {
            p.oval(argb(0x88FF8FA8), x - 4.0, 60.0, x + 4.0, 66.0);
        }
    });
}
