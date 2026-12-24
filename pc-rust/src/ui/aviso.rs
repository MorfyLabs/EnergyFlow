//! Aviso próprio do EnergyFlow: o cartão que aparece no canto da tela.

use crate::desenho::mascote::Mascote;
use crate::desenho::tela::{cortar, poligono, quebrar, Peso, Tela};
use crate::desenho::tema::Tema;

use super::ret;

pub const LARGURA: f32 = 380.0;
pub const ALTURA: f32 = 108.0;
pub const DURACAO: f64 = 8.0; // segundos

/// `resta` vai de 1 a 0 (a barrinha do tempo).
pub fn desenhar(p: &mut Tela, t: &Tema, titulo: &str, texto: &str, mascote: &mut Mascote, resta: f32, agora: f64) {
    let caixa = ret(1.0, 1.0, LARGURA - 2.0, ALTURA - 2.0).pontos(20.0);
    p.encher(poligono(&caixa, true), t.fundo.alfa(247));
    p.riscar(poligono(&caixa, true), t.azul.alfa(110), 1.2);
    p.guardado(|p| {
        p.mover(6.0, 8.0);
        mascote.pintar(p, 92.0, 92.0, agora);
    });
    p.redondo(mascote.cores().0, 20.0, ALTURA - 6.0, 20.0 + (LARGURA - 40.0) * resta.max(0.02), ALTURA - 3.0, 1.5);
    p.escrever(&cortar(titulo, 16.0, Peso::Forte, LARGURA - 140.0), 100.0, 34.0, 16.0, Peso::Forte, t.branco);
    p.escrever("EnergyFlow", 100.0, ALTURA - 14.0, 11.0, Peso::Normal, t.fraco);
    for (i, linha) in quebrar(texto, 13.0, Peso::Normal, LARGURA - 116.0).iter().take(2).enumerate() {
        p.escrever(linha, 100.0, 56.0 + 17.0 * i as f32, 13.0, Peso::Normal, t.suave);
    }
    for (a, b) in [(0.0, 1.0), (1.0, 0.0)] {
        p.linha(t.fraco, 1.6, LARGURA - 26.0, 18.0 + 9.0 * a, LARGURA - 17.0, 18.0 + 9.0 * b);
    }
}

/// O clique no X só fecha; no resto do aviso, também abre o programa.
pub fn abre(x: f32, y: f32) -> bool {
    x < LARGURA - 40.0 || y > 40.0
}
