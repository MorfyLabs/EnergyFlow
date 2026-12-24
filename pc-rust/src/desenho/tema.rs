//! As cores do app do celular (Ui.java).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

pub const fn argb(v: u32) -> Cor {
    Cor { r: (v >> 16) as u8, g: (v >> 8) as u8, b: v as u8, a: (v >> 24) as u8 }
}

impl Cor {
    pub const fn alfa(self, a: u8) -> Cor {
        Cor { a, ..self }
    }

    /// Com a transparência de 0 a 1.
    pub fn v(self, v: f32) -> Cor {
        self.alfa((255.0 * v.clamp(0.0, 1.0)).round() as u8)
    }
}

pub const BRANCA: Cor = argb(0xFFFFFFFF);

#[derive(Clone, Copy, Debug)]
pub struct Tema {
    pub claro: bool,
    pub fundo: Cor,
    pub branco: Cor, // texto principal
    pub suave: Cor,
    pub fraco: Cor,
    pub cartao: Cor,
    pub borda: Cor,
    pub verde: Cor,
    pub azul: Cor,
    pub amarelo: Cor,
    pub vermelho: Cor,
    pub lilas: Cor,
    pub rosa: Cor,
    pub tinta: Cor,
}

pub fn tema(claro: bool) -> Tema {
    let c = |l: u32, e: u32| argb(if claro { l } else { e });
    Tema {
        claro,
        fundo: c(0xFFF4F5FD, 0xFF0B0F22),
        branco: c(0xFF1C2244, 0xFFF4F6FF),
        suave: c(0xFF59628B, 0xFF9AA3C7),
        fraco: c(0xFF7C84AA, 0xFF6A7399),
        cartao: c(0xE6FFFFFF, 0xB3171E3D),
        borda: c(0x172A3577, 0x1FFFFFFF),
        verde: c(0xFF10B57E, 0xFF35E0A1),
        azul: c(0xFF1E9BEA, 0xFF52C7FF),
        amarelo: c(0xFFE9940F, 0xFFFFC566),
        vermelho: c(0xFFE94A6F, 0xFFFF6F8B),
        lilas: c(0xFF7E68F2, 0xFFA594FF),
        rosa: c(0xFFEA6CB2, 0xFFFF9BD2),
        tinta: c(0xFF263066, 0xFFFFFFFF),
    }
}
