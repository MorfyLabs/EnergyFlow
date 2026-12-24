//! O conteúdo de cada tela.

use crate::desenho::tela::{cortar, largura_texto, quebrar, Peso, Tela};
use crate::desenho::tema::{Cor, Tema};
use crate::desenho::mascote::{ESPECIAIS, MODELOS};
use crate::nucleo::detector::{porcentagem, CARREGANDO, DESCARREGANDO};
use crate::nucleo::eixo::DIA;
use crate::nucleo::estado::{duracao, Estado};
use crate::nucleo::eventos;

use super::grafico::{Grafico, PERIODOS};
use super::{fuso, hora, logo, ret, Acao, Alvo, Info, Janela, Ret, ABAS};

/// O que foi lido do banco, já em texto.
#[derive(Default)]
pub(crate) struct Dados {
    numeros: Vec<String>,           // Gráficos: média, mínima, máxima...
    dias: Vec<[String; 5]>,         // Gráficos: os últimos 7 dias
    resumo: [String; 3],            // Eventos: cartões
    eventos: Vec<(u8, String, i64, i64)>, // Eventos: tipo, data, t, mv
}

fn br(texto: String) -> String {
    texto.replace('.', ",")
}

impl Dados {
    pub(crate) fn carregar(&mut self, pagina: usize, e: &Estado, agora: i64, graficos: &mut [Grafico; 3]) {
        match pagina {
            0 => {
                for g in &mut graficos[..2] {
                    g.carregar(&e.banco, e.na_bateria(), agora);
                }
            }
            1 => {
                self.numeros_do_grafico(e, &mut graficos[2], agora);
                self.ultimos_dias(e, agora);
            }
            2 => self.lista_de_eventos(e, agora),
            _ => {}
        }
    }

    pub(crate) fn numeros_do_grafico(&mut self, e: &Estado, g: &mut Grafico, agora: i64) {
        g.carregar(&e.banco, e.na_bateria(), agora);
        let (de, ate) = (g.inicio, g.inicio + g.duracao);
        let v: Vec<_> = g.visiveis().collect();
        let mut textos = if v.is_empty() {
            vec!["--".to_string(); 3]
        } else {
            let media = v.iter().map(|p| p.med as f64).sum::<f64>() / v.len() as f64 / 1000.0;
            let menor = v.iter().map(|p| p.min).min().unwrap_or(0) as f64 / 1000.0;
            let maior = v.iter().map(|p| p.max).max().unwrap_or(0) as f64 / 1000.0;
            vec![br(format!("{media:.2} V")), br(format!("{menor:.2} V")), br(format!("{maior:.2} V"))]
        };
        textos.push(duracao(eventos::somar(&g.faixas, de, ate)));
        let lista = e.banco.eventos_desde(de).unwrap_or_default();
        textos.push(eventos::quedas(&lista, de, ate + 1).to_string());
        textos.push(v.iter().map(|p| p.min).min().map_or("--".into(), |m| format!("{}%", porcentagem(m as f64 / 1000.0))));
        self.numeros = textos;
    }

    fn ultimos_dias(&mut self, e: &Estado, agora: i64) {
        let hoje = (agora + fuso()).div_euclid(DIA) * DIA - fuso();
        let lista = e.banco.eventos_desde(hoje - 14 * DIA).unwrap_or_default();
        let intervalos = eventos::na_bateria(&lista, agora, e.na_bateria());
        self.dias.clear();
        for i in 0..7 {
            let de = hoje - i * DIA;
            let Some(p) = e.banco.agrupado(de, de + DIA, DIA, fuso()).unwrap_or_default().into_iter().next() else {
                continue;
            };
            let nome = match i {
                0 => "Hoje".into(),
                1 => "Ontem".into(),
                _ => hora(de, "%d/%m"),
            };
            self.dias.push([nome, br(format!("{:.2} V", p.med as f64 / 1000.0)),
                format!("{}%", porcentagem(p.min as f64 / 1000.0)), eventos::quedas(&lista, de, de + DIA).to_string(),
                duracao(eventos::somar(&intervalos, de, de + DIA))]);
        }
    }

    fn lista_de_eventos(&mut self, e: &Estado, agora: i64) {
        let semana = e.banco.eventos_desde(agora - 7 * DIA).unwrap_or_default();
        let intervalos = eventos::na_bateria(&semana, agora, e.na_bateria());
        self.resumo = [eventos::quedas(&semana, agora - 7 * DIA, agora + 1).to_string(),
            duracao(eventos::somar(&intervalos, agora - 7 * DIA, agora)),
            duracao(intervalos.iter().map(|(i, f)| f - i).max().unwrap_or(0))];
        self.eventos = e.banco.ultimos_eventos(200).unwrap_or_default().iter().rev()
            .map(|ev| (ev.tipo, hora(ev.t, "%d/%m/%Y %H:%M"), ev.t, ev.mv)).collect();
    }
}

pub fn nome_do_evento(tipo: u8) -> &'static str {
    match tipo {
        eventos::QUEDA => "Caiu a energia",
        eventos::VOLTOU => "A energia voltou",
        eventos::CHEIA => "Bateria carregada",
        eventos::BAIXA => "Bateria baixa",
        eventos::SEM_SINAL => "Perdeu o sinal do nobreak",
        _ => "O sinal voltou",
    }
}

fn cor_do_evento(t: &Tema, tipo: u8) -> Cor {
    match tipo {
        eventos::QUEDA => t.amarelo,
        eventos::VOLTOU | eventos::CHEIA => t.verde,
        eventos::BAIXA => t.vermelho,
        eventos::SEM_SINAL => t.suave,
        _ => t.azul,
    }
}

fn cor_do_estado(t: &Tema, e: &Estado) -> Cor {
    if !e.conectado {
        t.suave
    } else if e.porcento <= e.prefs.limite && !e.cheia {
        t.vermelho
    } else if e.modo == CARREGANDO && !e.cheia {
        t.azul
    } else if e.modo == DESCARREGANDO {
        t.amarelo
    } else {
        t.verde
    }
}

/// Uma coluna de cartões que vão sendo empilhados de cima para baixo.
struct Coluna {
    x: f32,
    l: f32,
    y: f32,
}

impl Janela {
    /// Cartão com título pequeno e um valor grande.
    fn numero(&self, p: &mut Tela, t: &Tema, r: Ret, titulo: &str, valor: &str) {
        self.cartao(p, t, r);
        p.escrever(titulo, r.x + 21.0, r.y + 28.0, 12.0, Peso::Normal, t.fraco);
        let mut px = 26.0;
        while px > 16.0 && largura_texto(valor, px, Peso::Forte) > r.l - 30.0 {
            px -= 1.0;
        }
        p.escrever(valor, r.x + 21.0, r.y + 66.0, px, Peso::Forte, t.branco);
    }

    pub(super) fn lateral(&mut self, p: &mut Tela, info: &Info, altura: f32) {
        let t = &info.tema;
        let e = info.estado;
        let c = ret(16.0, 16.0, 230.0, altura - 32.0);
        self.cartao(p, t, c);
        logo::desenhar(p, 37.0, 33.0, 44.0);
        p.escrever("EnergyFlow", 89.0, 61.0, 16.0, Peso::Forte, t.branco);
        for (i, nome) in ABAS.iter().enumerate() {
            let r = ret(37.0, 85.0 + 49.0 * i as f32, 188.0, 41.0);
            let marcado = i == self.aba;
            if marcado || self.em_cima(r) {
                p.redondo(t.azul.alfa(if marcado { 46 } else { 22 }), r.x, r.y, r.direita(), r.base(), 14.0);
            }
            p.escrever(nome, r.x + 14.0, r.y + 26.0, 15.0, if marcado { Peso::Forte } else { Peso::Normal },
                if marcado { t.branco } else { t.suave });
            self.alvo(r, Alvo::Menu(i));
        }
        let ip = &e.prefs.ip;
        let (nome, detalhe) = if e.demo {
            ("Dados de exemplo", "Demonstração ligada".to_string())
        } else if e.conectado {
            let u = e.uptime;
            ("Conectado", format!("ESP32 em {ip}\nLigado há {}d {}h", u / 86400, u % 86400 / 3600))
        } else if ip.is_empty() {
            ("Procurando…", "Procurando o ESP32 na rede".to_string())
        } else {
            ("Sem conexão", format!("Último endereço: {ip}"))
        };
        let linhas = quebrar(&detalhe, 12.0, Peso::Normal, 146.0);
        let a = 58.0 + 16.0 * linhas.len() as f32;
        let r = ret(37.0, c.base() - 21.0 - a, 188.0, a);
        self.cartao(p, t, r);
        p.escrever(nome, r.x + 21.0, r.y + 33.0, 16.0, Peso::Forte, t.branco);
        for (i, linha) in linhas.iter().enumerate() {
            p.escrever(linha, r.x + 21.0, r.y + 57.0 + 16.0 * i as f32, 12.0, Peso::Normal, t.fraco);
        }
    }

    pub(super) fn inicio(&mut self, p: &mut Tela, info: &Info, area: Ret) {
        let t = info.tema;
        let e = info.estado;
        let esquerda = (area.l - 6.0) * 0.4;
        let situacao = quebrar(e.explicacao(), 14.0, Peso::Normal, esquerda - 42.0);
        let alto = 66.0 + 18.0 * situacao.len() as f32;
        let r = ret(area.x, area.base() - alto, esquerda, alto);
        let medidor = ret(area.x, area.y, esquerda, r.y - area.y - 6.0);
        self.area_mascote = Some(medidor);
        self.alvo(medidor, Alvo::Mascote);
        self.cartao(p, &t, r);
        p.escrever(e.nome(), r.x + 21.0, r.y + 42.0, 26.0, Peso::Forte, cor_do_estado(&t, e));
        for (i, linha) in situacao.iter().enumerate() {
            p.escrever(linha, r.x + 21.0, r.y + 66.0 + 18.0 * i as f32, 14.0, Peso::Normal, t.suave);
        }

        let x = area.x + esquerda + 6.0;
        let l = area.direita() - x;
        let m = e.autonomia_minutos();
        let u = e.uptime;
        let ligado = if u >= 86400 {
            format!("{}d {}h", u / 86400, u % 86400 / 3600)
        } else if u >= 3600 {
            format!("{}h {}m", u / 3600, u % 3600 / 60)
        } else {
            format!("{} min", u / 60)
        };
        let valores = [br(format!("{:.2} V", e.volts)), br(format!("{:.2} V", e.volts / 3.0)),
            format!("{}h {}m", m / 60, m % 60), e.energia().to_string(), e.nivel().to_string(), ligado];
        let titulos = ["Tensão do pack", "Por célula", "Autonomia", "Energia", "Nível", "Ligado há"];
        let w = (l - 12.0) / 3.0;
        for i in 0..6 {
            let r = ret(x + (w + 6.0) * (i % 3) as f32, area.y + 97.0 * (i / 3) as f32, w, 91.0);
            self.numero(p, &t, r, titulos[i], if e.conectado { &valores[i] } else { "--" });
        }
        let topo = area.y + 194.0;
        let base = area.base() - 22.0;
        let h = (base - topo - 6.0) / 2.0;
        for (i, titulo) in ["Última hora", "Hoje"].iter().enumerate() {
            let r = ret(x, topo + (h + 6.0) * i as f32, l, h);
            self.cartao(p, &t, r);
            p.escrever(titulo, r.x + 21.0, r.y + 32.0, 16.0, Peso::Forte, t.branco);
            let g = ret(r.x + 16.0, r.y + 40.0, r.l - 32.0, r.a - 52.0);
            let relogio = self.relogio;
            if self.graficos[i].desenhar(p, &t, g, relogio, info.agora) {
                self.animando = true;
            }
            self.alvo(g, Alvo::Grafico(i));
        }
        p.escrever(&format!("Autonomia estimada com {} mAh e {} W", e.prefs.mah, e.prefs.watts), x, area.base() - 4.0,
            12.0, Peso::Normal, t.fraco);
    }

    pub(super) fn graficos_(&mut self, p: &mut Tela, info: &Info, area: Ret) {
        let t = info.tema;
        let mut x = area.x;
        for (i, (nome, periodo)) in PERIODOS.iter().enumerate() {
            let w = Janela::largura_botao(nome);
            let marcado = self.graficos[2].periodo == *periodo;
            self.botao(p, &t, ret(x, area.y, w, 36.0), nome, marcado, Alvo::Periodo(i));
            x += w + 6.0;
        }
        let mut x = area.direita();
        for (i, nome) in ["Tensão", "Carga"].iter().enumerate().rev() {
            let w = Janela::largura_botao(nome);
            x -= w;
            let marcado = self.graficos[2].carga == (i == 1);
            self.botao(p, &t, ret(x, area.y, w, 36.0), nome, marcado, Alvo::Tipo(i));
            x -= 6.0;
        }
        let dias = 70.0 + 26.0 * 7.0 + 8.0;
        let topo = area.y + 42.0;
        let h = (area.a - 42.0 - 91.0 - dias - 12.0).max(120.0);
        let r = ret(area.x, topo, area.l, h);
        self.cartao(p, &t, r);
        let g = ret(r.x + 16.0, r.y + 14.0, r.l - 32.0, r.a - 46.0);
        let relogio = self.relogio;
        if self.graficos[2].desenhar(p, &t, g, relogio, info.agora) {
            self.animando = true;
        }
        self.alvo(g, Alvo::Grafico(2));
        p.escrever("Roda do mouse: zoom. Arraste para andar no tempo. Faixa amarela: na bateria.", r.x + 21.0,
            r.base() - 14.0, 12.0, Peso::Normal, t.fraco);

        let y = r.base() + 6.0;
        let w = (area.l - 30.0) / 6.0;
        let titulos = ["Média", "Mínima", "Máxima", "Na bateria", "Quedas", "Menor carga"];
        for (i, titulo) in titulos.iter().enumerate() {
            let valor = self.dados.numeros.get(i).cloned().unwrap_or_else(|| "--".into());
            self.numero(p, &t, ret(area.x + (w + 6.0) * i as f32, y, w, 91.0), titulo, &valor);
        }
        let r = ret(area.x, y + 97.0, area.l, (area.base() - y - 97.0).max(60.0));
        self.cartao(p, &t, r);
        p.escrever("Últimos 7 dias", r.x + 21.0, r.y + 32.0, 16.0, Peso::Forte, t.branco);
        let coluna = (r.l - 42.0) / 5.0;
        for (i, nome) in ["Dia", "Média", "Menor carga", "Quedas", "Na bateria"].iter().enumerate() {
            p.escrever(nome, r.x + 21.0 + coluna * i as f32, r.y + 58.0, 12.0, Peso::Normal, t.fraco);
        }
        for (j, dia) in self.dados.dias.iter().enumerate() {
            for (i, texto) in dia.iter().enumerate() {
                p.escrever(texto, r.x + 21.0 + coluna * i as f32, r.y + 84.0 + 26.0 * j as f32, 14.0, Peso::Normal,
                    t.branco);
            }
        }
    }

    pub(super) fn eventos(&mut self, p: &mut Tela, info: &Info, area: Ret) {
        let t = info.tema;
        let w = (area.l - 12.0) / 3.0;
        for (i, titulo) in ["Quedas em 7 dias", "Tempo na bateria", "Maior queda"].iter().enumerate() {
            let valor = self.dados.resumo[i].clone();
            self.numero(p, &t, ret(area.x + (w + 6.0) * i as f32, area.y, w, 91.0), titulo, &valor);
        }
        let r = ret(area.x, area.y + 97.0, area.l, area.a - 97.0);
        self.cartao(p, &t, r);
        let dentro = r.encolher(20.0, 18.0);
        let total = 24.0 * self.dados.eventos.len().max(1) as f32 + 8.0;
        self.limitar_rolagem(1, total - dentro.a);
        let rolado = self.rolagem(1);
        let recorte = tiny_skia::Rect::from_xywh(dentro.x, dentro.y, dentro.l, dentro.a)
            .map(tiny_skia::PathBuilder::from_rect);
        p.guardado(|p| {
            if let Some(c) = &recorte {
                p.recortar(c);
            }
            if self.dados.eventos.is_empty() {
                p.escrever("Nada por aqui ainda.", dentro.x + 4.0, dentro.y + 20.0, 14.0, Peso::Normal, t.suave);
            }
            let primeiro = ((rolado / 24.0) as usize).saturating_sub(1);
            let quantos = (dentro.a / 24.0) as usize + 3;
            for (j, (tipo, data, _, mv)) in self.dados.eventos.iter().enumerate().skip(primeiro).take(quantos) {
                let y = dentro.y + 22.0 + 24.0 * j as f32 - rolado;
                p.circulo(cor_do_evento(&t, *tipo), dentro.x + 14.0, y - 4.5, 5.0);
                let nome = nome_do_evento(*tipo);
                p.escrever(nome, dentro.x + 28.0, y, 14.0, Peso::Normal, t.branco);
                let volts = if *mv != 0 { format!(" · {}", br(format!("{:.2} V", *mv as f64 / 1000.0))) } else { String::new() };
                p.escrever(&format!("{data}{volts}"), dentro.x + 34.0 + largura_texto(nome, 14.0, Peso::Normal), y,
                    14.0, Peso::Normal, t.fraco);
            }
        });
        self.puxador(p, &t, 1, ret(r.direita() - 16.0, dentro.y, 8.0, dentro.a), total);
    }

    /// A barra de rolagem, quando o conteúdo não cabe.
    fn puxador(&mut self, p: &mut Tela, t: &Tema, i: usize, trilho: Ret, total: f32) {
        if self.alcance[i] <= 0.0 {
            return;
        }
        let a = (trilho.a * trilho.a / total).max(30.0);
        let y = trilho.y + (trilho.a - a) * self.rolagem(i) / self.alcance[i];
        p.redondo(t.tinta.alfa(40), trilho.x, y, trilho.direita(), y + a, 4.0);
        self.alvo(ret(trilho.x - 4.0, y, trilho.l + 8.0, a), Alvo::Rolagem);
    }

    pub(super) fn ajustes(&mut self, p: &mut Tela, info: &Info, area: Ret) {
        let t = info.tema;
        let l = (area.l - 14.0 - 6.0) / 2.0;
        let rolado = self.rolagem(0);
        let mut esquerda = Coluna { x: area.x, l, y: area.y - rolado };
        let mut direita = Coluna { x: area.x + l + 6.0, l, y: area.y - rolado };
        let recorte = tiny_skia::Rect::from_xywh(area.x - 2.0, area.y - 1.0, area.l + 4.0, area.a + 2.0)
            .map(tiny_skia::PathBuilder::from_rect);
        let inicio = self.alvos.len();
        p.guardado(|p| {
            if let Some(c) = &recorte {
                p.recortar(c);
            }
            self.aparencia(p, info, &mut esquerda);
            self.solto(p, info, &mut esquerda);
            self.computador(p, info, &mut direita);
            self.nobreak(p, info, &mut direita);
            self.historico(p, info, &mut direita);
            self.demonstracao(p, info, &mut direita);
            self.sobre(p, info, &mut direita);
        });
        // o que rolou para fora da tela não recebe clique
        let mut i = inicio;
        while i < self.alvos.len() {
            let r = self.alvos[i].0;
            let y0 = r.y.max(area.y);
            let y1 = r.base().min(area.base());
            if y1 <= y0 {
                self.alvos.remove(i);
            } else {
                if self.alvos[i].1 != Alvo::Barra {
                    self.alvos[i].0 = ret(r.x, y0, r.l, y1 - y0);
                }
                i += 1;
            }
        }
        let total = esquerda.y.max(direita.y) + rolado - area.y;
        self.limitar_rolagem(0, total - area.a);
        self.puxador(p, &t, 0, ret(area.direita() - 9.0, area.y, 8.0, area.a), total);
    }

    /// Começa um cartão de altura `a` com título; devolve onde o conteúdo começa.
    fn secao(&mut self, p: &mut Tela, t: &Tema, c: &mut Coluna, a: f32, titulo: &str) -> (f32, f32, f32) {
        let r = ret(c.x, c.y, c.l, a);
        self.cartao(p, t, r);
        p.escrever(titulo, r.x + 21.0, r.y + 32.0, 16.0, Peso::Forte, t.branco);
        c.y += a + 6.0;
        (r.x + 21.0, r.y + 46.0, r.l - 42.0)
    }

    /// Um grupo de botões lado a lado; quebra a linha se não couber.
    fn opcoes(&mut self, p: &mut Tela, t: &Tema, x: f32, y: f32, l: f32, opcoes: &[(&str, bool, Acao)]) -> f32 {
        let (mut bx, mut by) = (x, y);
        for (nome, marcado, acao) in opcoes {
            let w = Janela::largura_botao(nome);
            if bx + w > x + l && bx > x {
                (bx, by) = (x, by + 42.0);
            }
            self.botao(p, t, ret(bx, by, w.min(l), 36.0), nome, *marcado, Alvo::Botao(acao.clone()));
            bx += w + 6.0;
        }
        by + 36.0
    }

    /// Texto à esquerda e a chave à direita; devolve a altura usada.
    #[allow(clippy::too_many_arguments)]
    fn linha_chave(&mut self, p: &mut Tela, t: &Tema, x: f32, y: f32, l: f32, texto: &str, detalhe: &str,
        id: &'static str, ligada: bool) -> f32 {
        p.escrever(texto, x, y + if detalhe.is_empty() { 18.0 } else { 14.0 }, 14.0, Peso::Normal, t.branco);
        if !detalhe.is_empty() {
            p.escrever(&cortar(detalhe, 12.0, Peso::Normal, l - 56.0), x, y + 31.0, 12.0, Peso::Normal, t.fraco);
        }
        self.chave(p, t, x + l - 46.0, y + if detalhe.is_empty() { 0.0 } else { 5.0 }, id, ligada);
        if detalhe.is_empty() { 34.0 } else { 42.0 }
    }

    fn aparencia(&mut self, p: &mut Tela, info: &Info, c: &mut Coluna) {
        let t = info.tema;
        let modelo = info.estado.prefs.modelo.min(10);
        let por_linha = (((c.l - 42.0 + 8.0) / 96.0) as usize).clamp(3, 6);
        let linhas = MODELOS.len().div_ceil(por_linha);
        let nota = quebrar(&format!("Especial: {}. Clique nele para ver.", ESPECIAIS[modelo]), 12.0, Peso::Normal,
            c.l - 42.0);
        let a = 46.0 + 36.0 + 30.0 + 104.0 * linhas as f32 + 16.0 * nota.len() as f32 + 16.0;
        let (x, mut y, l) = self.secao(p, &t, c, a, "Aparência");
        let tema = info.estado.prefs.tema;
        y = self.opcoes(p, &t, x, y, l, &[("Claro", tema == 0, Acao::Tema(0)), ("Escuro", tema == 1, Acao::Tema(1)),
            ("Automático", tema == 2, Acao::Tema(2))]);
        p.escrever("Mascote", x, y + 20.0, 12.0, Peso::Normal, t.fraco);
        y += 28.0;
        for (i, nome) in MODELOS.iter().enumerate() {
            let r = ret(x + 96.0 * (i % por_linha) as f32, y + 104.0 * (i / por_linha) as f32, 88.0, 96.0);
            self.botao(p, &t, r, "", i == modelo, Alvo::Botao(Acao::Modelo(i)));
            self.mini(p, &t, i, r.x + 10.0, r.y + 4.0);
            p.escrever_no_meio(nome, r.x + 44.0, r.base() - 8.0, 12.0, Peso::Normal, t.fraco);
        }
        y += 104.0 * linhas as f32;
        for (i, linha) in nota.iter().enumerate() {
            p.escrever(linha, x, y + 12.0 + 16.0 * i as f32, 12.0, Peso::Normal, t.fraco);
        }
    }

    fn solto(&mut self, p: &mut Tela, info: &Info, c: &mut Coluna) {
        let t = info.tema;
        let pr = &info.estado.prefs;
        let (pet, por_cima, raio, parado, seguir) = (pr.pet, pr.pet_por_cima, pr.pet_raio, pr.pet_parado, pr.pet_seguir);
        let (x, mut y, l) = self.secao(p, &t, c, if c.l - 42.0 < 370.0 { 344.0 } else { 302.0 }, "Mascote na área de trabalho");
        y += self.linha_chave(p, &t, x, y, l, "Soltar o mascote", "Ele anda pela tela e você arrasta para onde quiser.",
            "pet", pet);
        p.escrever("Onde ele fica", x, y + 14.0, 12.0, Peso::Normal, t.fraco);
        y = self.opcoes(p, &t, x, y + 22.0, l, &[("Só na área de trabalho", !por_cima, Acao::Chave("pet_por_cima", false)),
            ("Por cima dos programas", por_cima, Acao::Chave("pet_por_cima", true))]);
        p.escrever(&cortar("Tamanho (ou gire a roda do mouse em cima dele)", 12.0, Peso::Normal, l), x, y + 22.0, 12.0,
            Peso::Normal, t.fraco);
        self.barra(p, &t, ret(x, y + 28.0, l, 22.0), raio);
        y += 56.0;
        y += self.linha_chave(p, &t, x, y, l, "Ficar parado", "", "pet_parado", parado);
        y += self.linha_chave(p, &t, x, y, l, "Seguir o mouse", "", "pet_seguir", seguir);
        p.escrever(&cortar("Com jogo (ou vídeo) em tela cheia ele se esconde sozinho.", 12.0, Peso::Normal, l), x,
            y + 14.0, 12.0, Peso::Normal, t.fraco);
    }

    fn computador(&mut self, p: &mut Tela, info: &Info, c: &mut Coluna) {
        let t = info.tema;
        let pr = info.estado.prefs.clone();
        let (x, mut y, l) = self.secao(p, &t, c, 46.0 + 42.0 * 2.0 + 34.0 * 5.0 + 62.0 + 50.0, "No computador");
        y += self.linha_chave(p, &t, x, y, l, "Iniciar com o Windows", "Abre já na bandeja", "iniciar",
            info.inicia_com_windows);
        y += self.linha_chave(p, &t, x, y, l, "Continuar na bandeja ao fechar", "Para os alertas continuarem",
            "bandeja", pr.bandeja);
        y += self.linha_chave(p, &t, x, y, l, "Alertas no computador", "", "alertas", pr.alertas);
        p.escrever("Estilo do aviso", x, y + 12.0, 12.0, Peso::Normal, t.fraco);
        y = self.opcoes(p, &t, x, y + 20.0, l, &[("Do Windows", !pr.aviso_proprio, Acao::Chave("aviso_proprio", false)),
            ("Do EnergyFlow", pr.aviso_proprio, Acao::Chave("aviso_proprio", true))]) + 8.0;
        for (id, texto, ligada) in [("av_energia", "Queda e volta de energia", pr.av_energia),
            ("av_cheia", "Bateria carregada", pr.av_cheia), ("av_baixa", "Bateria baixa", pr.av_baixa),
            ("av_sinal", "Nobreak sem sinal", pr.av_sinal)] {
            y += self.linha_chave(p, &t, x, y, l, texto, "", id, ligada);
        }
        self.botao(p, &t, ret(x, y + 2.0, l, 36.0), "Testar notificação", false, Alvo::Botao(Acao::Testar));
    }

    fn nobreak(&mut self, p: &mut Tela, info: &Info, c: &mut Coluna) {
        let t = info.tema;
        let pr = info.estado.prefs.clone();
        let extra = if info.busca.is_empty() { 0.0 } else { 20.0 };
        let (x, mut y, l) = self.secao(p, &t, c, 46.0 + 64.0 * 4.0 + 52.0 + extra, "Nobreak");
        for (id, texto, valor) in [("ip", "IP do ESP32 (vazio = procurar sozinho)", pr.ip.clone()),
            ("mah", "Capacidade das baterias (mAh)", pr.mah.to_string()),
            ("watts", "Consumo do roteador (W)", pr.watts.to_string()),
            ("limite", "Avisar bateria baixa em (%)", pr.limite.to_string())] {
            p.escrever(texto, x, y + 12.0, 12.0, Peso::Normal, t.fraco);
            self.campo_texto(p, &t, ret(x, y + 20.0, l, 36.0), id, &valor, "");
            y += 64.0;
        }
        self.botao(p, &t, ret(x, y, l, 36.0), "Procurar o ESP32 agora", false, Alvo::Botao(Acao::Procurar));
        p.escrever(&cortar(info.busca, 12.0, Peso::Normal, l), x, y + 54.0, 12.0, Peso::Normal, t.fraco);
    }

    fn historico(&mut self, p: &mut Tela, info: &Info, c: &mut Coluna) {
        let t = info.tema;
        let nomes = [("Relatório PDF", Acao::Pdf), ("Planilha CSV", Acao::Csv), ("Apagar eventos", Acao::ApagarEventos),
            ("Apagar histórico", Acao::ApagarHistorico)];
        let cabe = nomes.iter().map(|(n, _)| Janela::largura_botao(n) + 6.0).sum::<f32>() - 6.0 <= c.l - 42.0;
        let (x, y, l) = self.secao(p, &t, c, if cabe { 98.0 } else { 140.0 }, "Histórico");
        let lista: Vec<(&str, bool, Acao)> = nomes.iter().map(|(n, a)| (*n, false, a.clone())).collect();
        self.opcoes(p, &t, x, y, l, &lista);
    }

    fn demonstracao(&mut self, p: &mut Tela, info: &Info, c: &mut Coluna) {
        let t = info.tema;
        let (x, y, l) = self.secao(p, &t, c, 104.0, "Demonstração");
        self.linha_chave(p, &t, x, y, l, "Dados de exemplo", "Para ver o app sem o ESP32. O histórico real não muda.",
            "demo", info.estado.demo);
    }

    fn sobre(&mut self, p: &mut Tela, info: &Info, c: &mut Coluna) {
        let t = info.tema;
        let texto = quebrar(info.atualizacao, 12.0, Peso::Normal, c.l - 42.0);
        let texto: Vec<_> = texto.into_iter().filter(|l| !l.is_empty()).take(6).collect();
        let extra = 16.0 * texto.len() as f32;
        let (x, mut y, l) = self.secao(p, &t, c, 46.0 + 24.0 + extra + 84.0 + 14.0, "Sobre");
        p.escrever(&cortar(&format!("EnergyFlow para Windows {} · © 2026 MorfyLabs", env!("CARGO_PKG_VERSION")), 14.0,
            Peso::Normal, l), x, y + 14.0, 14.0, Peso::Normal, t.suave);
        y += 24.0;
        for linha in &texto {
            p.escrever(linha, x, y + 12.0, 12.0, Peso::Normal, t.fraco);
            y += 16.0;
        }
        let nome = if info.botao_atualizar.is_empty() { "Aguarde…" } else { info.botao_atualizar };
        self.botao(p, &t, ret(x, y + 4.0, l, 36.0), nome, false, Alvo::Botao(Acao::Atualizar));
        self.botao(p, &t, ret(x, y + 46.0, l, 36.0), "Ver versões no GitHub", false, Alvo::Botao(Acao::Versoes));
    }

    pub(super) fn procurando(&mut self, p: &mut Tela, info: &Info, area: Ret) {
        let t = info.tema;
        let (cx, cy) = area.meio();
        let medidor = ret(cx - 140.0, cy - 205.0, 280.0, 260.0);
        self.area_mascote = Some(medidor);
        p.escrever_no_meio("Procurando o nobreak…", cx, cy + 108.0, 28.0, Peso::Forte, t.branco);
        p.escrever_no_meio("Deixe o computador na mesma rede Wi-Fi do ESP32. A busca é automática.", cx, cy + 137.0,
            14.0, Peso::Normal, t.suave);
        let conectar = Janela::largura_botao("Conectar");
        let demo = Janela::largura_botao("Ver com dados de exemplo");
        let total = 260.0 + 6.0 + conectar + 6.0 + demo;
        let x = cx - total / 2.0;
        self.campo_texto(p, &t, ret(x, cy + 152.0, 260.0, 36.0), "ip_busca", "", "Ou digite o IP (ex.: 192.168.0.42)");
        self.botao(p, &t, ret(x + 266.0, cy + 152.0, conectar, 36.0), "Conectar", false, Alvo::Conectar);
        self.botao(p, &t, ret(x + 272.0 + conectar, cy + 152.0, demo, 36.0), "Ver com dados de exemplo", false,
            Alvo::Botao(Acao::Demo));
    }
}
