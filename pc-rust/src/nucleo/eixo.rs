//! Contas do gráfico: janela de tempo, agrupamento e marcas dos eixos (Eixo.java).

pub const HORA: i64 = 3600;
pub const DIA: i64 = 86400;
pub const MENOR_JANELA: i64 = 300;

const GRUPOS: [i64; 14] = [60, 120, 300, 600, 900, 1800, HORA, 2 * HORA, 3 * HORA, 6 * HORA,
    12 * HORA, DIA, 2 * DIA, 7 * DIA];
const MARCAS: [i64; 19] = [60, 120, 300, 600, 900, 1800, HORA, 2 * HORA, 3 * HORA, 6 * HORA,
    12 * HORA, DIA, 2 * DIA, 5 * DIA, 7 * DIA, 14 * DIA, 30 * DIA, 60 * DIA, 120 * DIA];
const VALORES: [f64; 13] = [0.02, 0.05, 0.1, 0.2, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0];

/// Encolhe o período quando o histórico ainda é menor que ele.
pub fn ajustar(periodo: i64, primeiro: Option<i64>, agora: i64) -> i64 {
    match primeiro {
        None => periodo,
        Some(p) => periodo.min((agora - p).max(MENOR_JANELA)),
    }
}

pub fn momento(t: i64, grupo: i64, primeiro: Option<i64>, agora: i64) -> i64 {
    let meio = t + grupo / 2;
    agora.min(primeiro.map_or(meio, |p| meio.max(p)))
}

pub fn grupo(janela: i64, pontos: i64) -> i64 {
    GRUPOS.into_iter().find(|g| janela / g <= pontos).unwrap_or(GRUPOS[13])
}

pub fn lacuna(g: i64) -> i64 {
    660.max(g * 2 + 60)
}

/// (início, duração) sem passar do agora nem voltar antes dos dados.
pub fn limitar(inicio: i64, duracao: i64, primeiro: Option<i64>, agora: i64) -> (i64, i64) {
    let primeiro = primeiro.unwrap_or(agora);
    let maior = (31 * DIA).max(agora - primeiro);
    let duracao = duracao.min(maior).max(MENOR_JANELA);
    let minimo = primeiro.min(agora - duracao);
    (inicio.min(agora - duracao).max(minimo), duracao)
}

pub fn passo_tempo(janela: i64, maximo: i64) -> i64 {
    MARCAS.into_iter().find(|p| janela / p <= maximo).unwrap_or(MARCAS[18])
}

pub fn primeira_marca(inicio: i64, passo: i64, fuso: i64) -> i64 {
    (inicio + fuso + passo - 1).div_euclid(passo) * passo - fuso
}

pub fn passo_valor(faixa: f64, maximo: f64) -> f64 {
    VALORES.into_iter().find(|p| faixa / p <= maximo).unwrap_or(100.0)
}
